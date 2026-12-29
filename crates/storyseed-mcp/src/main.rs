mod starters;
use starters::{HelpArgs, Starter};
mod scene;
mod freehand;
mod review;
mod motion;
mod media;
mod studio;
mod speech;
use review::ReviewArgs;
use freehand::CurvesArgs;
use freehand::figure::FigureArgs;
use scene::SceneArgs;

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use anyhow::Context;
use base64::{engine::general_purpose::STANDARD, Engine};
use storyseed_core::{Canvas, CanvasInspect, CanvasStore, DrawCommand, ExportFormat};
use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::*,
    schemars::{self, JsonSchema},
    tool, tool_handler, tool_router, ErrorData, ServerHandler, ServiceExt,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};


// ---------------------------------------------------------------------------
// Tool argument types
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
struct CreateProjectArgs {
    /// Stable project name. Also used as the directory name under parent_dir.
    project_name: String,
    /// Parent directory where StorySeed will create <parent_dir>/<project_name>/.
    parent_dir: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct OpenProjectArgs {
    /// Absolute project root containing project.storyseed, assets/, and exports/.
    project_root: String,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Resolution {
    #[serde(rename = "1080p")]
    FullHd,
    #[serde(rename = "2k")]
    Qhd,
    #[serde(rename = "4k")]
    Uhd,
    #[serde(rename = "8k")]
    Uhd8,
    Dci2k,
    Dci4k,
    Dci8k,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct CreateCompositionArgs {
    /// Human-readable composition name.
    name: String,
    /// Editable example. Only figure, architecture, landscape, game, interior, transport, portrait, logo, education, product, food, map, diagram, chart, comic, poster and ui can also take a size or preset.
    /// Omit size for the original design. Ask help with the same options for steps.
    starter: Option<Starter>,
    #[serde(flatten)]
    edits: starters::Overrides,
    #[serde(flatten)]
    size: CanvasSize,
    /// Resolution in DPI (default: 72).
    dpi: Option<u32>,
    /// Background color "#RRGGBB" or "transparent" (default: transparent).
    background: Option<String>,
    /// Optional product-level type such as "ui_screen", "poster", or "keyframe".
    kind: Option<String>,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
struct CanvasSize {
    /// Custom width in pixels (1-8192). Supply both dimensions or a preset.
    width: Option<u32>,
    /// Custom height in pixels (1-8192).
    height: Option<u32>,
    /// 1080p, 2k (2560x1440), 4k (3840x2160), 8k (7680x4320), or dci2k/dci4k/dci8k.
    resolution: Option<Resolution>,
    /// Swap a preset's width and height. For custom sizes specify dimensions directly.
    #[serde(default)]
    portrait: bool,
}

impl CreateCompositionArgs {
    fn dimensions(&self) -> anyhow::Result<(u32, u32)> {
        if let Some(starter) = self.starter {
            let page = starter.sized(&self.size)?;
            return Ok((page.width, page.height));
        }
        anyhow::ensure!(self.edits.is_empty(), "starter_anchor, starter_toppings, starter_route, starter_steps, starter_data, starter_text, starter_colors and starter_figures require a starter");
        self.size.dimensions()
    }
}

impl CanvasSize {
    fn specified(&self) -> bool {
        self.width.is_some() || self.height.is_some() || self.resolution.is_some() || self.portrait
    }

    fn dimensions(&self) -> anyhow::Result<(u32, u32)> {
        match (self.width, self.height, self.resolution) {
            (Some(w), Some(h), None) if !self.portrait => {
                validate_canvas_size(w, h)?;
                Ok((w, h))
            }
            (None, None, Some(preset)) => {
                let (w, h) = match preset {
                    Resolution::FullHd => (1920, 1080),
                    Resolution::Qhd => (2560, 1440),
                    Resolution::Uhd => (3840, 2160),
                    Resolution::Uhd8 => (7680, 4320),
                    Resolution::Dci2k => (2048, 1080),
                    Resolution::Dci4k => (4096, 2160),
                    Resolution::Dci8k => (8192, 4320),
                };
                Ok(if self.portrait { (h, w) } else { (w, h) })
            }
            _ => anyhow::bail!("provide width and height, or resolution with optional portrait"),
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
struct PreviewArgs {
    #[serde(alias = "canvas_id", alias = "compositionId")]
    composition_id: String,
    /// Limit the PNG's longest edge in pixels (1-8192). Omit for the native image.
    max_edge: Option<u32>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct CompositionIdArgs {
    /// Composition ID returned by create_composition.
    #[serde(alias = "canvas_id", alias = "compositionId")]
    composition_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct RenameCompositionArgs {
    /// Composition ID returned by create_composition.
    #[serde(alias = "compositionId")]
    composition_id: String,
    /// New human-readable composition name.
    name: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct DrawArgs {
    /// Composition ID returned by create_composition.
    #[serde(alias = "canvas_id", alias = "compositionId")]
    composition_id: String,
    /// Array of drawing commands (JSON objects).
    commands: Vec<Value>,
    /// If true, return the rendered image as base64 in the response (default: false).
    #[serde(default)]
    return_image: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct UndoRedoArgs {
    /// Composition ID.
    #[serde(alias = "canvas_id", alias = "compositionId")]
    composition_id: String,
    /// Number of steps (default: 1).
    steps: Option<usize>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ExportArgs {
    /// Composition ID.
    #[serde(alias = "canvas_id", alias = "compositionId")]
    composition_id: String,
    /// Export format: "png", "jpeg", or "webp".
    format: String,
    /// JPEG quality 1-100 (default: 90).
    quality: Option<u8>,
    /// Sampling factor: 1 (default), 2 or 4.
    supersampling: Option<u8>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ExportCompositionArgs {
    /// Composition ID.
    #[serde(alias = "compositionId")]
    composition_id: String,
    /// Output filename inside exports/. Extension determines format.
    filename: String,
    /// JPEG quality 1-100 (default: 90).
    quality: Option<u8>,
    /// Sampling factor: 1 (default), 2 or 4.
    supersampling: Option<u8>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ImportAssetArgs {
    /// Absolute file path to import and copy into assets/.
    path: Option<String>,
    /// Base64-encoded asset payload. Use this instead of path when the caller already has bytes.
    #[serde(alias = "data", alias = "base64")]
    data_base64: Option<String>,
    /// Optional filename. Recommended for base64 imports so StorySeed can infer the extension.
    filename: Option<String>,
    /// Optional MIME type such as image/png, image/jpeg, or image/webp.
    mime_type: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct AssetIdArgs {
    /// Asset ID returned by import_asset.
    #[serde(alias = "assetId")]
    asset_id: String,
}

// ---------------------------------------------------------------------------
// Project/session model
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CompositionMeta {
    composition_id: String,
    name: String,
    kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    timeline: Option<motion::Timeline>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AssetRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    speech: Option<speech::Utterance>,
    asset_id: String,
    original_filename: String,
    stored_relative_path: String,
    mime_type: Option<String>,
    size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ProjectCompositionFile {
    composition_id: String,
    name: String,
    kind: Option<String>,
    canvas_base64: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    timeline: Option<motion::Timeline>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ProjectFile {
    #[serde(default, skip_serializing_if = "speech::Cast::is_empty")]
    cast: speech::Cast,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    edit: Option<media::Draft>,
    format_version: String,
    project_name: String,
    compositions: Vec<ProjectCompositionFile>,
    assets: Vec<AssetRecord>,
}

#[derive(Debug, Clone)]
struct ProjectContext {
    cast: speech::Cast,
    session_id: uuid::Uuid,
    edit: Option<media::Draft>,
    studio: Option<studio::Session>,
    project_name: String,
    project_root: PathBuf,
    project_file: PathBuf,
    assets_dir: PathBuf,
    exports_dir: PathBuf,
    composition_order: Vec<String>,
    compositions: HashMap<String, CompositionMeta>,
    asset_order: Vec<String>,
    assets: HashMap<String, AssetRecord>,
}

#[derive(Debug, Default)]
struct ServerState {
    store: CanvasStore,
    project: Option<ProjectContext>,
}

impl ServerState {
    fn create_project(&mut self, project_name: &str, parent_dir: &str) -> anyhow::Result<Value> {
        let trimmed_name = project_name.trim();
        if trimmed_name.is_empty() {
            anyhow::bail!("project_name cannot be empty");
        }

        let project_root = Path::new(parent_dir).join(trimmed_name);
        let project_file = project_root.join("project.storyseed");
        if project_file.exists() {
            anyhow::bail!(
                "project already exists at '{}' — use open_project instead",
                project_root.display()
            );
        }
        if project_root.exists() {
            let mut entries = fs::read_dir(&project_root)
                .with_context(|| format!("cannot read '{}'", project_root.display()))?;
            if entries.next().transpose()?.is_some() {
                anyhow::bail!(
                    "project root '{}' already exists and is not empty",
                    project_root.display()
                );
            }
        }

        fs::create_dir_all(project_root.join("assets"))?;
        fs::create_dir_all(project_root.join("exports"))?;

        self.store = CanvasStore::new();
        self.project = Some(ProjectContext {
            cast: speech::Cast::new(),
            session_id: uuid::Uuid::new_v4(),
            edit: None,
            studio: None,
            project_name: trimmed_name.to_string(),
            project_root: project_root.clone(),
            project_file: project_file.clone(),
            assets_dir: project_root.join("assets"),
            exports_dir: project_root.join("exports"),
            composition_order: Vec::new(),
            compositions: HashMap::new(),
            asset_order: Vec::new(),
            assets: HashMap::new(),
        });

        self.save_current_project()?;
        self.project_info_json()
    }

    fn open_project(&mut self, project_root: &str) -> anyhow::Result<Value> {
        let root = PathBuf::from(project_root);
        let project_file = root.join("project.storyseed");
        if !project_file.exists() {
            anyhow::bail!("project file not found: '{}'", project_file.display());
        }

        let data = fs::read(&project_file)?;
        let file: ProjectFile = serde_json::from_slice(&data)
            .with_context(|| format!("invalid project file '{}'", project_file.display()))?;

        let mut store = CanvasStore::new();
        let mut composition_order = Vec::new();
        let mut compositions = HashMap::new();
        for entry in file.compositions {
            let bytes = STANDARD.decode(entry.canvas_base64).with_context(|| {
                format!("invalid composition payload: {}", entry.composition_id)
            })?;
            let mut canvas = Canvas::from_project_bytes(&bytes)
                .with_context(|| format!("cannot load composition: {}", entry.composition_id))?;
            canvas.id = entry.composition_id.clone();
            if let Some(timeline) = &entry.timeline {
                timeline.validate(&canvas).with_context(|| format!("invalid timeline: {}", entry.composition_id))?;
            }
            store.insert(canvas);
            composition_order.push(entry.composition_id.clone());
            compositions.insert(
                entry.composition_id.clone(),
                CompositionMeta {
                    composition_id: entry.composition_id,
                    name: entry.name,
                    kind: entry.kind,
                    timeline: entry.timeline,
                },
            );
        }

        let mut asset_order = Vec::new();
        let mut assets = HashMap::new();
        for asset in file.assets {
            asset_order.push(asset.asset_id.clone());
            assets.insert(asset.asset_id.clone(), asset);
        }

        for (engine, voices) in &file.cast {
            engine.check(voices)?;
        }
        self.store = store;
        self.project = Some(ProjectContext {
            cast: file.cast,
            session_id: uuid::Uuid::new_v4(),
            edit: file.edit,
            studio: None,
            project_name: file.project_name,
            project_root: root.clone(),
            project_file,
            assets_dir: root.join("assets"),
            exports_dir: root.join("exports"),
            composition_order,
            compositions,
            asset_order,
            assets,
        });

        self.project_info_json()
    }

    fn project(&self) -> anyhow::Result<&ProjectContext> {
        self.project.as_ref().ok_or_else(|| {
            anyhow::anyhow!("no project open — call create_project or open_project first")
        })
    }

    fn project_mut(&mut self) -> anyhow::Result<&mut ProjectContext> {
        self.project.as_mut().ok_or_else(|| {
            anyhow::anyhow!("no project open — call create_project or open_project first")
        })
    }

    fn project_info_json(&self) -> anyhow::Result<Value> {
        let project = self.project()?;
        let compositions = project
            .composition_order
            .iter()
            .filter_map(|id| project.compositions.get(id))
            .map(|meta| {
                json!({
                    "composition_id": meta.composition_id,
                    "name": meta.name,
                    "kind": meta.kind,
                })
            })
            .collect::<Vec<_>>();
        let assets = project
            .asset_order
            .iter()
            .filter_map(|id| project.assets.get(id))
            .map(asset_json)
            .collect::<Vec<_>>();
        Ok(json!({
            "project_name": project.project_name,
            "project_root": project.project_root.to_string_lossy(),
            "project_file": project.project_file.to_string_lossy(),
            "assets_dir": project.assets_dir.to_string_lossy(),
            "exports_dir": project.exports_dir.to_string_lossy(),
            "composition_count": compositions.len(),
            "asset_count": assets.len(),
            "compositions": compositions,
            "assets": assets,
        }))
    }

    fn create_composition(&mut self, args: &CreateCompositionArgs) -> anyhow::Result<Value> {
        let (width, height) = args.dimensions()?;
        let composition_id = self.next_composition_id()?;
        let mut canvas = Canvas::new(
            width,
            height,
            args.dpi.unwrap_or(72),
            args.background.as_deref().or_else(|| args.starter.map(|s| s.page().background)),
        )?;
        canvas.id = composition_id.clone();
        // Finish every step on the private canvas before registering or saving it.
        if let Some(starter) = args.starter {
            starter.sized(&args.size)?.paint(&mut canvas, self, &args.edits)?;
        }
        self.store.insert(canvas);

        let meta = CompositionMeta {
            composition_id: composition_id.clone(),
            name: args.name.clone(),
            kind: args.kind.clone(),
            timeline: None,
        };
        let project = self.project_mut()?;
        project.composition_order.push(composition_id.clone());
        project.compositions.insert(composition_id.clone(), meta);

        self.save_current_project()?;
        self.composition_info_json(&composition_id)
    }

    fn list_compositions_json(&self) -> anyhow::Result<Value> {
        let project = self.project()?;
        let list = project
            .composition_order
            .iter()
            .map(|id| self.composition_info_json(id))
            .collect::<anyhow::Result<Vec<_>>>()?;
        Ok(json!({ "compositions": list }))
    }

    fn composition_info_json(&self, composition_id: &str) -> anyhow::Result<Value> {
        let project = self.project()?;
        let meta = project
            .compositions
            .get(composition_id)
            .ok_or_else(|| anyhow::anyhow!("composition not found: {composition_id}"))?;
        let canvas = self.store.get(composition_id)?;
        Ok(canvas_summary_json(meta, canvas))
    }

    fn rename_composition(&mut self, composition_id: &str, name: &str) -> anyhow::Result<Value> {
        let project = self.project_mut()?;
        let meta = project
            .compositions
            .get_mut(composition_id)
            .ok_or_else(|| anyhow::anyhow!("composition not found: {composition_id}"))?;
        meta.name = name.to_string();
        self.save_current_project()?;
        self.composition_info_json(composition_id)
    }

    fn delete_composition(&mut self, composition_id: &str) -> anyhow::Result<Value> {
        let project = self.project_mut()?;
        if project.compositions.remove(composition_id).is_none() {
            anyhow::bail!("composition not found: {composition_id}");
        }
        project.composition_order.retain(|id| id != composition_id);
        let removed = self.store.remove(composition_id);
        if !removed {
            anyhow::bail!("composition store entry missing: {composition_id}");
        }
        self.save_current_project()?;
        Ok(json!({
            "deleted": true,
            "composition_id": composition_id,
        }))
    }

    fn import_asset(&mut self, args: &ImportAssetArgs) -> anyhow::Result<Value> {
        let source_count =
            usize::from(args.path.is_some()) + usize::from(args.data_base64.is_some());
        if source_count != 1 {
            anyhow::bail!("provide exactly one of path or data_base64");
        }

        let asset_id = self.next_asset_id()?;
        let original_filename = resolve_original_filename(args, &asset_id)?;
        if let Some(path) = &args.path {
            let file = fs::File::open(path).with_context(|| format!("cannot open asset '{path}'"))?;
            anyhow::ensure!(file.metadata()?.is_file(), "expected a regular asset file");
            self.store_asset(original_filename, args.mime_type.clone(), file)
        } else {
            let bytes = STANDARD
                .decode(normalize_base64_input(args.data_base64.as_deref().unwrap()))
                .context("invalid base64 asset payload")?;
            self.store_asset(original_filename, args.mime_type.clone(), bytes.as_slice())
        }
    }

    fn store_asset(&mut self, original_filename: String, mime_type: Option<String>, input: impl std::io::Read) -> anyhow::Result<Value> {
        let record = self.stage_asset(original_filename, mime_type, input, None)?;
        if let Err(err) = self.save_current_project() {
            self.rollback_asset(&record);
            return Err(err);
        }
        Ok(asset_json(&record))
    }

    fn rollback_asset(&mut self, record: &AssetRecord) {
        if let Some(project) = self.project.as_mut() {
            project.asset_order.pop();
            project.assets.remove(&record.asset_id);
            let _ = fs::remove_file(project.project_root.join(&record.stored_relative_path));
        }
    }

    fn stage_asset(&mut self, original_filename: String, mime_type: Option<String>, mut input: impl std::io::Read, speech: Option<speech::Utterance>) -> anyhow::Result<AssetRecord> {
        let project = self.project()?;
        let asset_id = self.next_asset_id()?;
        let extension =
            infer_extension(&original_filename, mime_type.as_deref()).unwrap_or("bin");
        anyhow::ensure!(!extension.contains(['/', '\\', ':']) && !extension.chars().any(char::is_control), "invalid asset extension");
        let stem = sanitize_stem(
            Path::new(&original_filename)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("asset"),
        );
        let stored_filename = format!("{asset_id}-{stem}.{extension}");
        let stored_relative_path = format!("assets/{stored_filename}");
        let stored_path = media::directory(project, "assets")?.join(&stored_filename);
        let mut output = fs::File::create_new(&stored_path)?;
        let result = std::io::copy(&mut input, &mut output);
        drop(output);
        let size_bytes = result.inspect_err(|_| { let _ = fs::remove_file(&stored_path); })?;
        let inferred = mime_from_extension(extension);
        let mime_type = mime_type.or_else(|| inferred.map(str::to_string));

        let record = AssetRecord {
            speech,
            asset_id: asset_id.clone(),
            original_filename,
            stored_relative_path,
            mime_type,
            size_bytes,
        };

        let project = self.project_mut()?;
        project.asset_order.push(asset_id.clone());
        project.assets.insert(asset_id.clone(), record.clone());
        Ok(record)
    }

    fn list_assets_json(&self) -> anyhow::Result<Value> {
        let project = self.project()?;
        let assets = project
            .asset_order
            .iter()
            .filter_map(|id| project.assets.get(id))
            .map(asset_json)
            .collect::<Vec<_>>();
        Ok(json!({ "assets": assets }))
    }

    fn asset_info_json(&self, asset_id: &str) -> anyhow::Result<Value> {
        let project = self.project()?;
        let asset = project
            .assets
            .get(asset_id)
            .ok_or_else(|| anyhow::anyhow!("asset not found: {asset_id}"))?;
        Ok(asset_json(asset))
    }

    fn save_current_project(&self) -> anyhow::Result<Value> {
        let project = self.project()?;
        fs::create_dir_all(&project.project_root)?;
        fs::create_dir_all(&project.assets_dir)?;
        fs::create_dir_all(&project.exports_dir)?;

        let compositions = project
            .composition_order
            .iter()
            .map(|id| -> anyhow::Result<ProjectCompositionFile> {
                let meta = project
                    .compositions
                    .get(id)
                    .ok_or_else(|| anyhow::anyhow!("composition metadata missing: {id}"))?;
                let canvas = self.store.get(id)?;
                Ok(ProjectCompositionFile {
                    composition_id: meta.composition_id.clone(),
                    name: meta.name.clone(),
                    kind: meta.kind.clone(),
                    canvas_base64: STANDARD.encode(canvas.to_project_bytes()?),
                    timeline: meta.timeline.clone(),
                })
            })
            .collect::<anyhow::Result<Vec<_>>>()?;
        let assets = project
            .asset_order
            .iter()
            .filter_map(|id| project.assets.get(id))
            .cloned()
            .collect::<Vec<_>>();

        let file = ProjectFile {
            cast: project.cast.clone(),
            edit: project.edit.clone(),
            format_version: "1".to_string(),
            project_name: project.project_name.clone(),
            compositions,
            assets,
        };
        let data = serde_json::to_vec_pretty(&file)?;
        // A failed save must not truncate the last usable animation or edit.
        let temp = project.project_root.join(format!(".save-{}", uuid::Uuid::new_v4()));
        let mut output = fs::File::create_new(&temp)?;
        let result = std::io::Write::write_all(&mut output, &data).and_then(|_| output.sync_all());
        drop(output);
        result.and_then(|_| fs::rename(&temp, &project.project_file))
            .inspect_err(|_| { let _ = fs::remove_file(&temp); })?;
        Ok(json!({
            "saved": true,
            "project_file": project.project_file.to_string_lossy(),
            "bytes": data.len(),
            "composition_count": project.composition_order.len(),
            "asset_count": project.asset_order.len(),
        }))
    }

    fn draw_commands(&self, commands: &[Value]) -> anyhow::Result<Vec<DrawCommand>> {
        let mut resolved = Vec::with_capacity(commands.len());
        for command in commands {
            resolved.push(self.resolve_command(command)?);
        }
        Ok(resolved)
    }

    fn resolve_command(&self, command: &Value) -> anyhow::Result<DrawCommand> {
        let mut value = command.clone();
        if let Some(obj) = value.as_object_mut() {
            let is_image = obj.get("type").and_then(Value::as_str) == Some("image");
            let has_data = obj.get("data").and_then(Value::as_str).is_some();
            let asset_id = obj
                .get("asset_id")
                .or_else(|| obj.get("assetId"))
                .and_then(Value::as_str);
            if is_image && !has_data {
                if let Some(asset_id) = asset_id {
                    let base64 = self.asset_base64(asset_id)?;
                    obj.insert("data".to_string(), Value::String(base64));
                }
            }
        }
        serde_json::from_value(value).map_err(|e| anyhow::anyhow!("invalid command: {e}"))
    }

    fn asset_base64(&self, asset_id: &str) -> anyhow::Result<String> {
        let project = self.project()?;
        let asset = project
            .assets
            .get(asset_id)
            .ok_or_else(|| anyhow::anyhow!("asset not found: {asset_id}"))?;
        let asset_path = project.project_root.join(&asset.stored_relative_path);
        let bytes = fs::read(&asset_path)
            .with_context(|| format!("cannot read asset '{}'", asset_path.display()))?;
        Ok(STANDARD.encode(bytes))
    }

    fn next_composition_id(&self) -> anyhow::Result<String> {
        let project = self.project()?;
        Ok(next_id("cmp", |candidate| {
            !project.compositions.contains_key(candidate)
        }))
    }

    fn next_asset_id(&self) -> anyhow::Result<String> {
        let project = self.project()?;
        Ok(next_id("ast", |candidate| {
            !project.assets.contains_key(candidate)
        }))
    }

    fn export_bytes(
        &self,
        composition_id: &str,
        format_name: &str,
        quality: Option<u8>,
        supersampling: Option<u8>,
    ) -> anyhow::Result<(Vec<u8>, ExportFormat, u8)> {
        let format = parse_format(format_name)?;
        let factor = export_factor(supersampling)?;
        let canvas = self.store.get(composition_id)?;
        let bytes = canvas.encode_with_supersampling(format, quality, Some(factor))?;
        Ok((bytes, format, factor))
    }

    fn export_to_file(
        &self,
        composition_id: &str,
        filename: &str,
        quality: Option<u8>,
        supersampling: Option<u8>,
    ) -> anyhow::Result<Value> {
        validate_export_filename(filename)?;
        let format = format_from_path(filename)?;
        let factor = export_factor(supersampling)?;
        let canvas = self.store.get(composition_id)?;
        let bytes = canvas.encode_with_supersampling(format, quality, Some(factor))?;
        let project = self.project()?;
        let output_path = project.exports_dir.join(filename);
        if let Some(parent) = output_path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&output_path, &bytes)?;
        Ok(json!({
            "saved": true,
            "composition_id": composition_id,
            "path": output_path.to_string_lossy(),
            "bytes": bytes.len(),
            "supersampling": factor,
            "width": canvas.width,
            "height": canvas.height,
        }))
    }

    fn apply_draw_transaction(
        &mut self,
        composition_id: &str,
        commands: &[DrawCommand],
    ) -> anyhow::Result<()> {
        let snapshot = self.store.get(composition_id)?.to_project_bytes()?;
        let mut staged = Canvas::from_project_bytes(&snapshot)?;
        staged.id = composition_id.to_string();
        staged.apply_commands(commands)?;
        self.store.insert(staged);
        Ok(())
    }
}

fn next_id(prefix: &str, is_free: impl Fn(&str) -> bool) -> String {
    let mut n = 1usize;
    loop {
        let candidate = format!("{prefix}_{n:03}");
        if is_free(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

type ToolResult = Result<CallToolResult, ErrorData>;

fn ok_json(value: Value) -> ToolResult {
    let text = serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string());
    Ok(CallToolResult::success(vec![Content::text(text)]))
}

fn ok_json_with_image(value: Value, image: Content) -> ToolResult {
    let text = serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string());
    Ok(CallToolResult::success(vec![Content::text(text), image]))
}

fn err_result(msg: impl std::fmt::Display) -> ToolResult {
    Ok(CallToolResult::error(vec![Content::text(msg.to_string())]))
}

fn canvas_image(canvas: &Canvas) -> Content {
    let png = canvas.encode(ExportFormat::Png, None).unwrap_or_default();
    Content::image(STANDARD.encode(&png), "image/png")
}

fn canvas_summary_json(meta: &CompositionMeta, canvas: &Canvas) -> Value {
    let layer_names: Vec<&str> = canvas.layers.iter().map(|l| l.name.as_str()).collect();
    let mut info = json!({
        "composition_id": meta.composition_id,
        "name": meta.name,
        "kind": meta.kind,
        "width": canvas.width,
        "height": canvas.height,
        "dpi": canvas.dpi,
        "revision": canvas.revision,
        "active_layer": canvas.active_layer,
        "layer_count": canvas.layers.len(),
        "layers": layer_names,
        "command_count": canvas.command_history().len(),
    });
    if let Some(timeline) = &meta.timeline {
        info["timeline"] = json!(timeline.clone().authored());
    }
    info
}

fn inspect_summary_json(meta: &CompositionMeta, inspect: &CanvasInspect) -> Value {
    json!({
        "composition_id": meta.composition_id,
        "name": meta.name,
        "kind": meta.kind,
        "inspect": inspect,
    })
}

fn asset_json(asset: &AssetRecord) -> Value {
    json!({
        "asset_id": asset.asset_id,
        "original_filename": asset.original_filename,
        "stored_relative_path": asset.stored_relative_path,
        "mime_type": asset.mime_type,
        "size_bytes": asset.size_bytes,
    })
}

fn validate_canvas_size(width: u32, height: u32) -> anyhow::Result<()> {
    if width == 0 || height == 0 || width > 8192 || height > 8192 {
        anyhow::bail!("width and height must be 1-8192");
    }
    Ok(())
}

fn export_factor(requested: Option<u8>) -> anyhow::Result<u8> {
    match requested.unwrap_or(1) {
        factor @ (1 | 2 | 4) => Ok(factor),
        _ => anyhow::bail!("supersampling must be one of: 1, 2, 4"),
    }
}

fn parse_format(format: &str) -> anyhow::Result<ExportFormat> {
    match format {
        "png" => Ok(ExportFormat::Png),
        "jpeg" | "jpg" => Ok(ExportFormat::Jpeg),
        "webp" => Ok(ExportFormat::Webp),
        _ => anyhow::bail!("format must be png, jpeg, or webp"),
    }
}

fn format_from_path(path: &str) -> anyhow::Result<ExportFormat> {
    let lower = path.to_lowercase();
    if lower.ends_with(".png") {
        Ok(ExportFormat::Png)
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        Ok(ExportFormat::Jpeg)
    } else if lower.ends_with(".webp") {
        Ok(ExportFormat::Webp)
    } else {
        anyhow::bail!("unsupported extension in '{path}' — use .png, .jpg, or .webp");
    }
}

fn mime_from_format(format: ExportFormat) -> &'static str {
    match format {
        ExportFormat::Png => "image/png",
        ExportFormat::Jpeg => "image/jpeg",
        ExportFormat::Webp => "image/webp",
    }
}

fn validate_export_filename(filename: &str) -> anyhow::Result<()> {
    let path = Path::new(filename);
    if path.has_root() || matches!(path.components().next(), Some(std::path::Component::Prefix(_))) {
        anyhow::bail!("filename must be relative to exports/");
    }
    if path
        .components()
        .any(|component| matches!(component, std::path::Component::ParentDir))
    {
        anyhow::bail!("filename must stay within exports/");
    }
    Ok(())
}

fn normalize_base64_input(input: &str) -> &str {
    if let Some((_, suffix)) = input.split_once("base64,") {
        suffix
    } else {
        input
    }
}

fn resolve_original_filename(args: &ImportAssetArgs, asset_id: &str) -> anyhow::Result<String> {
    if let Some(filename) = &args.filename {
        return Ok(filename.clone());
    }
    if let Some(path) = &args.path {
        if let Some(name) = Path::new(path).file_name().and_then(|s| s.to_str()) {
            return Ok(name.to_string());
        }
    }
    if let Some(ext) = args.mime_type.as_deref().and_then(mime_to_extension) {
        return Ok(format!("{asset_id}.{ext}"));
    }
    anyhow::bail!("filename or mime_type is required for base64 imports")
}

fn infer_extension<'a>(filename: &'a str, mime_type: Option<&'a str>) -> Option<&'a str> {
    Path::new(filename)
        .extension()
        .and_then(|s| s.to_str())
        .or_else(|| mime_type.and_then(mime_to_extension))
}

fn mime_to_extension(mime_type: &str) -> Option<&str> {
    match mime_type {
        "image/png" => Some("png"),
        "image/jpeg" => Some("jpg"),
        "image/webp" => Some("webp"),
        "video/mp4" => Some("mp4"),
        "video/webm" => Some("webm"),
        "video/quicktime" => Some("mov"),
        "video/x-matroska" => Some("mkv"),
        "audio/wav" | "audio/x-wav" => Some("wav"),
        "audio/mpeg" => Some("mp3"),
        "audio/mp4" => Some("m4a"),
        "audio/ogg" => Some("ogg"),
        "audio/flac" => Some("flac"),
        _ => None,
    }
}

fn mime_from_extension(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "mp4" | "m4v" => Some("video/mp4"),
        "webm" => Some("video/webm"),
        "mov" => Some("video/quicktime"),
        "mkv" => Some("video/x-matroska"),
        "wav" => Some("audio/wav"),
        "mp3" => Some("audio/mpeg"),
        "m4a" => Some("audio/mp4"),
        "ogg" | "opus" => Some("audio/ogg"),
        "flac" => Some("audio/flac"),
        _ => None,
    }
}

fn sanitize_stem(input: &str) -> String {
    let sanitized = input
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_string();
    if sanitized.is_empty() {
        "asset".to_string()
    } else {
        sanitized
    }
}

// ---------------------------------------------------------------------------
// Server
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct StorySeedServer {
    state: std::sync::Arc<Mutex<ServerState>>,
    tool_router: ToolRouter<Self>,
}

#[tool_router]
impl StorySeedServer {
    #[tool(
        name = "review_drawing",
        description = r#"Inspect or correct draw_curves and draw_figure strokes. Select stroke:1, command_range:[1,3], command_ranges:[[1,1],[3,4]] or object_id. Reports location, coverage and up to 16 most frequent base_colors with counts. Use recolor:{from:"E45831",to:"3865D2"} alone to replace an exact base color. Use auto_place:true to find a clear spot, center:[50,50] to move, target:[10,20,80,90] to fit, or front:true to uncover. Disjoint selections support recolor, center or target. Coordinates are page percentages. Preview by default. Repeat with apply:true and revision from preview to commit one undoable edit."#
    )]
    fn review_drawing(&self, Parameters(args): Parameters<ReviewArgs>) -> ToolResult {
        let mut state = self.state.lock().unwrap();
        match state.store.get_mut(&args.composition_id).and_then(|canvas| args.run(canvas)) {
            Ok(report) => ok_json(report),
            Err(error) => err_result(error),
        }
    }

    #[tool(
        name = "draw_figure",
        description = r#"Draw a person, cat, fox or custom skeleton. Example: {"composition_id":"cmp_001","pose":"wave"}. People can stand, wave, stride or jump. Pets sit. Attach parts at named joints like right_hand. Use subject:"custom" with joints and bones for other shapes. Returns pixel anchors for draw_curves. Use preview_only to plan or style:"skeleton" to draw guides."#
    )]
    fn draw_figure(&self, Parameters(args): Parameters<FigureArgs>) -> ToolResult {
        let mut state = self.state.lock().unwrap();
        match state.store.get_mut(&args.composition_id).and_then(|canvas| args.run(canvas)) {
            Ok(report) => ok_json(report),
            Err(error) => err_result(error),
        }
    }

    #[tool(
        name = "draw_curves",
        description = r#"Paint curves through [x,y] points. Use 0..100 across the page, y down. Choose ink, graphite, pencil, pen, wash, watercolor, fur or fill. For graphite use paper:"sketch" for finer texture on broad strokes and buildup:true for back-and-forth shading. For sketching use grade:"2b", tip:"fine" for thin details with fewer grain gaps, tip:"side" for shading or omit tip for regular lines. For open graphite strokes use touch:"gesture" for accented bends and a long lift, "taper" for symmetric tips, "flick" for a lifted end, or give pressure per point (0..1). For open graphite choose hand:0.55 to pin every waypoint or flow:0.55 to vary a whole line while pinning endpoints and corners. To check spacing before painting use preview_only:true with check:{"separate":true,"suggest":true}. Add top-level light:"top_left" to shade all fills with highlights and soft shadows. Use curve:"natural" for organic contours and corners:[2] to keep point 2 sharp. Example fur guide: {"brush":"fur","points":[[20,50],[50,40],[80,50]],"width":5}. Add repeat:{"count":10} for petals. One undo for the group."#
    )]
    fn draw_curves(&self, Parameters(args): Parameters<CurvesArgs>) -> ToolResult {
        let mut state = self.state.lock().unwrap();
        match state.store.get_mut(&args.composition_id).and_then(|canvas| args.run(canvas)) {
            Ok(report) => ok_json(report),
            Err(error) => err_result(error),
        }
    }

    #[tool(
        name = "draw_scene",
        description = r#"Place shapes without calculating coordinates. Send all objects together. Example objects: [{"shape":"box","width":4,"height":1},{"relation":"above"}]. Each item defaults to right_of the previous one. Use rect, triangle and ellipse for 2D, or mix box, sphere, cylinder and cone for 3D. Auto-fits the canvas. Set style to ink for transparent outlines or hatch for pen shading. preview_only=true returns pixel anchors without drawing."#
    )]
    fn draw_scene(&self, Parameters(args): Parameters<SceneArgs>) -> ToolResult {
        let mut state = self.state.lock().unwrap();
        match state.store.get_mut(&args.composition_id).and_then(|canvas| args.run(canvas)) {
            Ok(report) => ok_json(report),
            Err(error) => err_result(error),
        }
    }

    fn new() -> Self {
        Self {
            state: std::sync::Arc::new(Mutex::new(ServerState::default())),
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        name = "create_project",
        description = "Create a new StorySeed project under parent_dir/project_name. Initializes project.storyseed, assets/, and exports/. A project must be open before you can create compositions or import assets."
    )]
    fn create_project(&self, Parameters(args): Parameters<CreateProjectArgs>) -> ToolResult {
        let mut state = self.state.lock().unwrap();
        match state.create_project(&args.project_name, &args.parent_dir) {
            Ok(value) => ok_json(value),
            Err(e) => err_result(format!("create_project failed: {e}")),
        }
    }

    #[tool(
        name = "open_project",
        description = "Open an existing local project."
    )]
    fn open_project(&self, Parameters(args): Parameters<OpenProjectArgs>) -> ToolResult {
        let mut state = self.state.lock().unwrap();
        match state.open_project(&args.project_root) {
            Ok(value) => ok_json(value),
            Err(e) => err_result(format!("open_project failed: {e}")),
        }
    }

    #[tool(
        name = "get_project_info",
        description = "Return the current project root, project file, assets/ and exports/ directories, plus the current compositions and assets."
    )]
    fn get_project_info(&self) -> ToolResult {
        let state = self.state.lock().unwrap();
        match state.project_info_json() {
            Ok(value) => ok_json(value),
            Err(e) => err_result(e),
        }
    }

    #[tool(
        name = "save_project",
        description = "Save every composition and the asset registry to project.storyseed inside the current project root."
    )]
    fn save_project(&self) -> ToolResult {
        let state = self.state.lock().unwrap();
        match state.save_current_project() {
            Ok(value) => ok_json(value),
            Err(e) => err_result(format!("save_project failed: {e}")),
        }
    }

    #[tool(
        name = "create_composition",
        description = "Create an editable canvas from a starter (figure, architecture, landscape, game, interior, transport, portrait, logo, education, product, food, map, diagram, chart, comic, poster and ui also accept sizing), width and height, or resolution (1080p, 2k, 4k, 8k, dci2k, dci4k, dci8k) and optional portrait. Returns composition_id."
    )]
    fn create_composition(
        &self,
        Parameters(args): Parameters<CreateCompositionArgs>,
    ) -> ToolResult {
        let mut state = self.state.lock().unwrap();
        match state.create_composition(&args) {
            Ok(value) => ok_json(value),
            Err(e) => err_result(format!("create_composition failed: {e}")),
        }
    }

    #[tool(
        name = "list_compositions",
        description = "List all compositions in the current project with IDs, names, sizes, and command counts."
    )]
    fn list_compositions(&self) -> ToolResult {
        let state = self.state.lock().unwrap();
        match state.list_compositions_json() {
            Ok(value) => ok_json(value),
            Err(e) => err_result(e),
        }
    }

    #[tool(
        name = "get_composition_info",
        description = "Return metadata for a composition, including its dimensions, revision, layer count, and command count."
    )]
    fn get_composition_info(&self, Parameters(args): Parameters<CompositionIdArgs>) -> ToolResult {
        let state = self.state.lock().unwrap();
        match state.composition_info_json(&args.composition_id) {
            Ok(value) => ok_json(value),
            Err(e) => err_result(e),
        }
    }

    #[tool(
        name = "rename_composition",
        description = "Rename a composition without changing its composition_id."
    )]
    fn rename_composition(
        &self,
        Parameters(args): Parameters<RenameCompositionArgs>,
    ) -> ToolResult {
        let mut state = self.state.lock().unwrap();
        match state.rename_composition(&args.composition_id, &args.name) {
            Ok(value) => ok_json(value),
            Err(e) => err_result(format!("rename_composition failed: {e}")),
        }
    }

    #[tool(
        name = "delete_composition",
        description = "Delete a composition from the current project."
    )]
    fn delete_composition(&self, Parameters(args): Parameters<CompositionIdArgs>) -> ToolResult {
        let mut state = self.state.lock().unwrap();
        match state.delete_composition(&args.composition_id) {
            Ok(value) => ok_json(value),
            Err(e) => err_result(format!("delete_composition failed: {e}")),
        }
    }

    #[tool(
        name = "import_asset",
        description = "Copy an image, audio or video into project assets. Provide path or data_base64. Use the asset_id in a drawing or set_edit. For large files prefer path."
    )]
    fn import_asset(&self, Parameters(args): Parameters<ImportAssetArgs>) -> ToolResult {
        let mut state = self.state.lock().unwrap();
        match state.import_asset(&args) {
            Ok(value) => ok_json(value),
            Err(e) => err_result(format!("import_asset failed: {e}")),
        }
    }

    #[tool(
        name = "list_assets",
        description = "List all imported assets registered in the current project."
    )]
    fn list_assets(&self) -> ToolResult {
        let state = self.state.lock().unwrap();
        match state.list_assets_json() {
            Ok(value) => ok_json(value),
            Err(e) => err_result(e),
        }
    }

    #[tool(
        name = "get_asset_info",
        description = "Return metadata for a single asset, including its stored_relative_path inside assets/."
    )]
    fn get_asset_info(&self, Parameters(args): Parameters<AssetIdArgs>) -> ToolResult {
        let state = self.state.lock().unwrap();
        match state.asset_info_json(&args.asset_id) {
            Ok(value) => ok_json(value),
            Err(e) => err_result(e),
        }
    }

    #[tool(
        name = "draw",
        description = "Execute drawing commands on a composition. Each command is a JSON object with a \"type\" field.\n\nPaint commands: stroke, fill, erase, scatter, fill_path, bezier, smudge\nEffect commands: diffuse, set_paper_grain, gradient, shadow, blur\nVector/text: text (supports align: left/center/right), text_box, rect, ellipse, line, arrow, polygon\nPath commands: path_stroke, path_shape\nImage: either provide data:\"<base64>\" directly, or import an asset first and use {\"type\":\"image\",\"asset_id\":\"ast_001\",...}\nClip commands: clip_rect, clip_ellipse, clip_path\nMask commands: mask_image, mask_layer\nLayer commands: layer_create, layer_select, layer_set_opacity, layer_set_visible, clear_layer\nTransform commands: translate, rotate, scale, flip\n\nUse return_image=true only when you need to visually inspect the result. Use inspect_canvas for structural state. Call `help` for full command reference with examples."
    )]
    fn draw(&self, Parameters(args): Parameters<DrawArgs>) -> ToolResult {
        let mut state = self.state.lock().unwrap();
        let commands = match state.draw_commands(&args.commands) {
            Ok(commands) => commands,
            Err(e) => return err_result(format!("invalid command: {e}")),
        };

        if let Err(e) = state.apply_draw_transaction(&args.composition_id, &commands) {
            return err_result(format!("draw failed: {e}"));
        }

        let value = match state.composition_info_json(&args.composition_id) {
            Ok(value) => value,
            Err(e) => return err_result(e),
        };
        if args.return_image {
            let canvas = match state.store.get(&args.composition_id) {
                Ok(canvas) => canvas,
                Err(e) => return err_result(e),
            };
            ok_json_with_image(value, canvas_image(canvas))
        } else {
            ok_json(value)
        }
    }

    #[tool(
        name = "get_canvas",
        description = "Get the rendered PNG and metadata. Use max_edge=960 for a small preview of large canvases. width/height always describe the original."
    )]
    fn get_canvas(&self, Parameters(args): Parameters<PreviewArgs>) -> ToolResult {
        let mut state = self.state.lock().unwrap();
        let canvas = match state.store.get(&args.composition_id) {
            Ok(canvas) => canvas,
            Err(e) => return err_result(e),
        };
        let mut info = match state.composition_info_json(&args.composition_id) {
            Ok(info) => info,
            Err(e) => return err_result(e),
        };
        let Some(edge) = args.max_edge else {
            let image = canvas_image(canvas);
            studio::focus(&mut state, &args.composition_id, None);
            return ok_json_with_image(info, image);
        };
        if !(1..=8192).contains(&edge) {
            return err_result("max_edge must be 1-8192");
        }
        match canvas.preview_png(edge) {
            Ok((png, w, h)) => {
                studio::focus(&mut state, &args.composition_id, None);
                info["preview_width"] = json!(w);
                info["preview_height"] = json!(h);
                ok_json_with_image(info, Content::image(STANDARD.encode(png), "image/png"))
            }
            Err(e) => err_result(e),
        }
    }

    #[tool(
        name = "inspect_canvas",
        description = "Return structured inspection data for a composition: size, revision, command_count, active_layer, and per-layer visibility/non-empty pixel count/bounds."
    )]
    fn inspect_canvas(&self, Parameters(args): Parameters<CompositionIdArgs>) -> ToolResult {
        let state = self.state.lock().unwrap();
        let canvas = match state.store.get(&args.composition_id) {
            Ok(canvas) => canvas,
            Err(e) => return err_result(e),
        };
        let project = match state.project() {
            Ok(project) => project,
            Err(e) => return err_result(e),
        };
        let meta = match project.compositions.get(&args.composition_id) {
            Some(meta) => meta,
            None => return err_result(format!("composition not found: {}", args.composition_id)),
        };
        ok_json(inspect_summary_json(meta, &canvas.inspect()))
    }

    #[tool(
        name = "undo",
        description = "Undo the last drawing operation(s) on a composition."
    )]
    fn undo(&self, Parameters(args): Parameters<UndoRedoArgs>) -> ToolResult {
        let mut state = self.state.lock().unwrap();
        let canvas = match state.store.get_mut(&args.composition_id) {
            Ok(canvas) => canvas,
            Err(e) => return err_result(e),
        };
        if let Err(e) = canvas.undo(args.steps.unwrap_or(1)) {
            return err_result(e);
        }
        match state.composition_info_json(&args.composition_id) {
            Ok(value) => ok_json(value),
            Err(e) => err_result(e),
        }
    }

    #[tool(
        name = "redo",
        description = "Redo a previously undone operation on a composition."
    )]
    fn redo(&self, Parameters(args): Parameters<UndoRedoArgs>) -> ToolResult {
        let mut state = self.state.lock().unwrap();
        let canvas = match state.store.get_mut(&args.composition_id) {
            Ok(canvas) => canvas,
            Err(e) => return err_result(e),
        };
        if let Err(e) = canvas.redo(args.steps.unwrap_or(1)) {
            return err_result(e);
        }
        match state.composition_info_json(&args.composition_id) {
            Ok(value) => ok_json(value),
            Err(e) => err_result(e),
        }
    }

    #[tool(
        name = "export",
        description = "Export a composition as a base64 image in the specified format (png, jpeg, webp). Prefer export_composition for large outputs that should be saved directly under exports/."
    )]
    fn export(&self, Parameters(args): Parameters<ExportArgs>) -> ToolResult {
        let state = self.state.lock().unwrap();
        match state.export_bytes(
            &args.composition_id,
            &args.format,
            args.quality,
            args.supersampling,
        ) {
            Ok((bytes, format, factor)) => {
                let canvas = match state.store.get(&args.composition_id) {
                    Ok(canvas) => canvas,
                    Err(e) => return err_result(e),
                };
                ok_json_with_image(
                    json!({
                        "composition_id": args.composition_id,
                        "format": args.format,
                        "supersampling": factor,
                        "width": canvas.width,
                        "height": canvas.height,
                    }),
                    Content::image(STANDARD.encode(bytes), mime_from_format(format)),
                )
            }
            Err(e) => err_result(format!("export failed: {e}")),
        }
    }

    #[tool(
        name = "export_composition",
        description = "Save one PNG, JPEG or WebP file under exports/ at native size."
    )]
    fn export_composition(
        &self,
        Parameters(args): Parameters<ExportCompositionArgs>,
    ) -> ToolResult {
        let state = self.state.lock().unwrap();
        match state.export_to_file(
            &args.composition_id,
            &args.filename,
            args.quality,
            args.supersampling,
        ) {
            Ok(value) => ok_json(value),
            Err(e) => err_result(format!("export_composition failed: {e}")),
        }
    }

    #[tool(
        name = "set_timeline",
        description = "Replace one composition's full animation timeline, or pass clear:true to remove it. Use get_composition_info to read it first and save_project to persist. Frame numbers start at zero, end is exclusive. Actors can walk to a canvas x percent, turn, nod, grin or look worried. Use high_fives for paired palm contact while standing. Independent of drawing undo."
    )]
    fn set_timeline(&self, Parameters(args): Parameters<motion::SetArgs>) -> ToolResult {
        let mut state = self.state.lock().unwrap();
        match args.apply(&mut state) {
            Ok(info) => ok_json(info),
            Err(e) => err_result(e),
        }
    }

    #[tool(
        name = "preview_frame",
        description = "Render one zero-based animation frame as a PNG. Optionally supply a candidate timeline to preview without saving or editing the project. No FFmpeg needed."
    )]
    fn preview_frame(&self, Parameters(args): Parameters<motion::FrameArgs>) -> ToolResult {
        let mut state = self.state.lock().unwrap();
        match args.preview(&state) {
            Ok((info, png)) => {
                if args.timeline.is_none() {
                    studio::focus(&mut state, &args.composition_id, Some(args.frame));
                }
                ok_json_with_image(info, Content::image(STANDARD.encode(png), "image/png"))
            }
            Err(e) => err_result(e),
        }
    }

    #[tool(
        name = "export_video",
        description = "Render a timeline to a new H.264 MP4 in exports/. Built-in silent video encoding. Optional foley uses the local media processor. Use assemble_dialogue and export_edit for dialogue audio."
    )]
    async fn export_video(&self, Parameters(args): Parameters<motion::ExportArgs>) -> ToolResult {
        let job = args.prepare(&self.state.lock().unwrap());
        let job = match job {
            Ok(job) => job,
            Err(e) => return err_result(e),
        };
        match tokio::task::spawn_blocking(move || job.run()).await {
            Ok(Ok(info)) => ok_json(info),
            Ok(Err(e)) => err_result(format!("video export failed: {e:#}")),
            Err(e) => err_result(e),
        }
    }

    #[tool(name = "get_media", description = "List local images, video and audio sources, live canvases, and the saved edit with revision. Use import_asset for external files, export_composition for stills or export_video for animations.")]
    fn get_media(&self) -> ToolResult {
        match media::info(&self.state.lock().unwrap()) {
            Ok(value) => ok_json(value),
            Err(e) => err_result(e),
        }
    }

    #[tool(name = "set_voices", description = "Replace and save one engine's project voice defaults for up to 16 characters. Read get_media.cast first. Empty voices clears that engine. Existing audio and edits are unchanged.")]
    fn set_voices(&self, Parameters(args): Parameters<speech::SetVoices>) -> ToolResult {
        match args.apply(&mut self.state.lock().unwrap()) {
            Ok(value) => ok_json(value),
            Err(e) => err_result(e),
        }
    }

    #[tool(name = "synthesize_dialogue", description = "Generate 1–4 Mandarin lines. Check get_media.speech and cast first. Local by default. Only with explicit user consent use doubao and allow_cloud=true to send uncached lines and style to Volcengine (may incur charges). Saves or reuses WAV assets without replacing the edit. Copy dialogue, fps and frames to set_timeline, merge cues into actions, then assemble_dialogue. For audition set alternatives=true with identical text and actor. Returns takes instead of timing instructions.")]
    async fn synthesize_dialogue(&self, Parameters(args): Parameters<speech::Dialogue>) -> ToolResult {
        match speech::synthesize(&self.state, args, None).await {
            Ok(value) => ok_json(value),
            Err(e) => err_result(format!("{e:#}")),
        }
    }

    #[tool(name = "arrange_dialogue", description = "Preview a new linked shot order or crossfade with retimed audio and captions. Does not render or save. Pass the result to set_edit to save.")]
    async fn arrange_dialogue(&self, Parameters(args): Parameters<media::sequence::Arrange>) -> ToolResult {
        match args.preview(&self.state.lock().unwrap()) {
            Ok(value) => ok_json(value),
            Err(e) => err_result(format!("{e:#}")),
        }
    }

    #[tool(name = "assemble_dialogue", description = "Render 1–12 animated canvases in order and create a linked edit with up to 24 spoken lines, captions and optional dissolves. Use get_media revision and each canvas id and animation token. Then export_edit. Requires an empty edit unless replace is explicit.")]
    async fn assemble_dialogue(&self, Parameters(args): Parameters<media::sequence::Assemble>) -> ToolResult {
        match args.apply(&self.state, None).await {
            Ok(value) => ok_json(value),
            Err(e) => err_result(format!("{e:#}")),
        }
    }

    #[tool(name = "retake_shot", description = "Re-render and save just one linked shot with revised movement, camera, appearance or foley. Pass revision and animation from get_media and a full timeline from get_composition_info. Keep fps, frames and dialogue unchanged. Preserves captions, audio tracks and other clips. Use export_edit afterwards.")]
    async fn retake_shot(&self, Parameters(args): Parameters<media::dub::Retake>) -> ToolResult {
        match args.apply(&self.state, None).await {
            Ok(value) => ok_json(value),
            Err(e) => err_result(format!("{e:#}")),
        }
    }

    #[tool(name = "replace_dialogue", description = "Apply one synthesized WAV to a line in a linked sequence or single whole animated clip. Re-render only that shot, retime lips, actions, tracks and captions, and save. Read get_media first. Refuses conflicting edits. Use export_edit for the finished video.")]
    async fn replace_dialogue(&self, Parameters(args): Parameters<media::dub::Replace>) -> ToolResult {
        match args.apply(&self.state, None).await {
            Ok(value) => ok_json(value),
            Err(e) => err_result(format!("{e:#}")),
        }
    }

    #[tool(name = "set_edit", description = "Replace and save the shared edit using revision from get_media. Order 1–12 videos or stills, trim in seconds, optionally set crossfade seconds per cut, mix up to 4 tracks and add up to 24 captions. Track delays and caption times refer to the finished video after overlaps. Source is an asset ID or exports/name.mp4. Render with export_edit.")]
    fn set_edit(&self, Parameters(args): Parameters<media::Draft>) -> ToolResult {
        match args.apply(&mut self.state.lock().unwrap()) {
            Ok(value) => ok_json(value),
            Err(e) => err_result(e),
        }
    }

    #[tool(name = "convert_media", description = "Convert a single local video or audio file (up to 300 seconds) without changing the current edit. MP4/WebM/MOV/MKV video, or extract or convert audio to WAV/FLAC/MP3/M4A. No overwrite.")]
    async fn convert_media(&self, Parameters(args): Parameters<media::Convert>) -> ToolResult {
        let job = args.prepare(&self.state.lock().unwrap());
        match media::convert(job).await {
            Ok(value) => ok_json(value),
            Err(e) => err_result(format!("{e:#}")),
        }
    }

    #[tool(name = "export_edit", description = "Render the specified saved revision to a new MP4, WebM, MOV or MKV, or extract the mixed audio to WAV/FLAC/MP3/M4A. Filename selects format. No overwrite.")]
    async fn export_edit(&self, Parameters(args): Parameters<media::ExportEdit>) -> ToolResult {
        let job = args.prepare(&self.state.lock().unwrap());
        match media::export(job).await {
            Ok(value) => ok_json(value),
            Err(e) => err_result(format!("{e:#}")),
        }
    }

    #[tool(name = "open_studio", description = "On request only, return a private local URL to preview the current project and edit clips. Does not open a browser. Valid until project switch or MCP exit.")]
    async fn open_studio(&self) -> ToolResult {
        match studio::start(self.state.clone()).await {
            Ok(value) => ok_json(value),
            Err(e) => err_result(e),
        }
    }

    #[tool(name = "close_studio", description = "Stop the local preview and editing server for this project. Unsaved browser changes will not be stored.")]
    fn close_studio(&self) -> ToolResult {
        match self.state.lock().unwrap().project_mut() {
            Ok(project) => ok_json(json!({"closed": project.studio.take().is_some()})),
            Err(e) => err_result(e),
        }
    }

    #[tool(
        name = "help",
        description = "Show the quick-start guide. Pass starter for its editable drawing steps without creating a canvas."
    )]
    fn help(&self, Parameters(args): Parameters<HelpArgs>) -> ToolResult {
        if let Some(starter) = args.starter {
            return match args.recipe(starter) {
                Ok(recipe) => ok_json(recipe),
                Err(e) => err_result(e),
            };
        }
        if args.compact || args.size.specified() || args.background.is_some() || !args.edits.is_empty() {
            return err_result(anyhow::anyhow!("select a starter for compact help, size, background or custom edits"));
        }
        let text = r##"# StorySeed Quick-Start Guide

## Animation
Create a background composition (try interior, 1280x720). Set a timeline with set_timeline:
{"composition_id":"c1","timeline":{"fps":24,"frames":96,"actors":[{"id":"guest","x":25,"ground":92,"height":75,"actions":[{"kind":"wave","start":6,"end":90,"cycles":3},{"kind":"blink","start":31,"end":34}]}]}}
Replace c1 with the actual ID. preview_frame takes composition_id and frame. get_composition_info returns the editable timeline.
Use save_project to persist. export_video takes composition_id and filename like hello.mp4. get_canvas and still exports show the background alone.

## Editing and sound
Use import_asset to copy media into the project. get_media lists source IDs, the current edit and its revision.
Example set_edit for a new project with hello.mp4 and an imported voice track:
{"revision":0,"edit":{"clips":[{"source":"exports/hello.mp4","start":0,"end":3}],"audio":{"source":"ast_001","delay":0.25,"volume":0.8}}}
Use actual IDs and revision. set_edit saves immediately. Pass its returned revision to export_edit with a new filename, e.g. {"revision":1,"filename":"mix.mp4"}.
convert_media takes source and filename without changing the edit. Only call open_studio when the user wants the private local editing page. close_studio stops it.

## Editable starters
After create_project try create_composition with {"name":"Sketch","starter":"comic"}.
Use get_canvas to inspect it. Only figure, architecture, landscape, game, interior, transport, portrait, logo, education, product, food, map, diagram, chart, comic, poster and ui accept a custom size or preset (short edge >=320px, aspect ratio 2:5 to 5:2).
Try {"name":"Festival","starter":"poster","resolution":"4k","portrait":true} or {"name":"Tour","starter":"ui","width":960,"height":960}.
For comic, left and right become top and bottom on square or portrait pages. Keep starter_figures bounds in the original 960x540 design percentages.
For starter "game", set starter_platform to 1 through 4 to position the traveler. Compact help gives the landing points in order.
For "landscape", starter_horizon sets the horizon 35 to 70 percent down from the top.
For "figure", use starter_poses with 1 to 6 actions, e.g. ["stand",{"pose":"wave","mirror":true},"stride","jump"]. Compact help gives the grid and ground positions.
For "architecture", starter_floors chooses 1 to 3 floors below the gable. Compact help returns the cabin bounds and door location.
For starter "architecture", "landscape", "portrait" or "transport", use starter_anchor "left", "center" (default) or "right" to position the subject. The separate portrait flag rotates resolution presets.
Pass the same sizing options to help for matching steps. Omit dimensions for all other starters.
To change just the words, use starter_text, e.g. {"name":"Trip","starter":"comic","starter_text":{"left":"Ready?","right":"Go!"}}.
Ask help with {"starter":"comic","compact":true} for editable text, colors, figures and two-line fields.
For example, create_composition with {"name":"Fox","starter":"comic","starter_colors":{"coat":"#62358A"},"starter_figures":{"right_person":{"pose":"jump"},"right_pet":{"subject":"fox"}}}.
Pass edits to help without compact to get the customized steps.
For a custom version, call help with {"starter":"comic"} first. Create a blank canvas
with the returned canvas settings and a name, edit the steps and use the actual composition_id.
For a single series use {"name":"Change","starter":"chart","starter_data":[["A",12],["B",-7.5],["C",0]],"starter_text":{"title":"Change","subtitle":"Units"}}.
Pass 1-12 label/number pairs in display order. Omit starter_data for sample values. See help with starter chart for axis ticks and orientation.
For an ordered flow use {"name":"Review","starter":"diagram","starter_steps":["Draft",{"title":"Review","detail":"Check labels"},"Export"]}.
Use 2-10 steps. Set starter_text.title and subtitle for the page. Follow numbered arrows, alternating direction on successive rows. No automatic branches.
For packaging try {"name":"Citrus","starter":"product","resolution":"2k","starter_text":{"name":"Island Orchard","flavor":"YUZU","caption":"Fresh harvest"}}. Name and caption fit two lines. Wide and tall layouts repeat the brand outside the label.
For noodles use {"name":"Lunch","starter":"food","starter_toppings":["egg","mushroom","nori"]}. Up to 6 portions, repeats OK, [] for plain. Ask help with starter food and compact:true for choices.
For a schematic route use {"name":"Walk","starter":"map","starter_route":["Gate","Bridge","Hill"]}.
Or position 2-10 stops with optional bends: [["Gate",5,80],[45,80],["Hill",90,10]]. Coordinates 0-100 from top left, not GPS. Up to 32 total points. No navigation.
See the starter enum for choices. Product details are examples.

## Workflow
1. `create_project` — create a new project folder
2. `create_composition` — create a canvas (width × height)
3. `draw` — execute drawing commands on the composition
4. `get_canvas` / `inspect_canvas` — preview or inspect the result
5. `export` / `export_composition` — export to PNG/JPEG/WebP

## MCP Tools

| Tool | Description |
|---|---|
| `create_project` | Create a new project folder with project.storyseed, assets/, exports/ |
| `open_project` | Open an existing project on either plan |
| `get_project_info` | Show current project info |
| `save_project` | Persist project to disk |
| `create_composition` | Set width and height, or resolution such as "4k" with optional portrait |
| `list_compositions` | List all compositions |
| `get_composition_info` | Get composition metadata |
| `rename_composition` | Rename a composition |
| `delete_composition` | Delete a composition |
| `import_asset` | Import an image asset |
| `list_assets` | List imported assets |
| `get_asset_info` | Get asset metadata |
| `draw_curves` | Smooth brush strokes through [x,y] points on a 0..100 page. |
| `draw_figure` | Draw a posed person or seated pet and return pixel anchors. |
| `review_drawing` | Inspect stroke coverage and geometry. Move, fit or bring a selection forward. |
| `draw_scene` | Position shapes by relation, with optional perspective. No pixel math needed. |
| `draw` | Execute drawing commands |
| `get_canvas` | Get image + metadata. Optional max_edge limits preview size only |
| `inspect_canvas` | Get structural state (layers, bounds) |
| `undo` / `redo` | Undo/redo operations |
| `export` | Export as base64 image |
| `export_composition` | Save to exports/ directory. Both exports support native 8K. Sampling factors: 1 (default), 2 or 4. |
| `help` | This help guide |

## Inspect and correct freehand strokes
Use review_drawing with a command_range returned by draw_curves or draw_figure. Tag draw_curves strokes with object_id to review them together, or supply command_ranges. Disjoint selections support center and target. A single stroke uses its command number, counting from 1.
For a covered stroke try {"composition_id":"YOUR_ID","stroke":1,"auto_place":true}. This searches for a clear position without resizing or changing order.
Preview {"composition_id":"YOUR_ID","stroke":1,"center":[50,50],"front":true}. Compare before and after.
Repeat with apply:true and revision from preview. Use the new command_range after reordering. Undo reverts the entire correction.

## Figures with draw_figure
Send {"composition_id":"YOUR_ID","pose":"wave"} or {"composition_id":"YOUR_ID","subject":"cat"}.
Use bounds [left,top,right,bottom] in page percentages. The character fits a square centered inside.
Try fit:"content" for a tall prop or a narrow area. It estimates the extent of the character and parts together.
Hand and foot targets use local 0..100 coordinates. Mirror flips the whole figure after posing.
Use preview_only to inspect anchors (pixels), local_anchors and adjusted_targets. Then attach parts at those names.
Add return_strokes:true for a draw_curves payload you can edit and replay. Combine with preview_only:true to avoid painting twice.
For example add "parts":[{"at":"right_hand","strokes":[{"points":[[0,0],[0,-16]],"width":1}]}].
For custom skeletons try {"composition_id":"YOUR_ID","subject":"custom","joints":{"a":[25,70],"b":[60,30]},"bones":[{"path":["a","b"]}]}.

## Freehand drawing with draw_curves
Send {"composition_id":"YOUR_ID","strokes":[{"points":[[15,85],[38,32],[82,15]],"width":4,"color":"#237060"}]}.
Default units are percentages of the canvas, width is percent of the shorter side. Use units "px" for draw_scene anchors.
Choose brush ink (tapered), pen (even), pencil, wash (soft translucent stroke), watercolor, fur or fill (closed shape).
Set antialias to true at the top level to smooth the edges of flat fills.
For rounded fills add "light":"top_left" alongside strokes. On individual fills set light to "none" for flat color, shadow to false to hide the cast shadow, or gloss to 0..1 to control highlights.
Use "curve":"natural" to round contours. "corners":[2,5] keeps points 2 and 5 sharp (count from 1) and selects natural automatically.
Try {"brush":"fur","points":[[20,50],[50,40],[80,50]],"width":5}. Width controls hair length. The guide is invisible. Hairs lean forward on the left (above for a left-to-right guide). Use "side":"right" to switch sides. Optional strands (1..512) and seed control density and variation.
Try {"brush":"watercolor","points":[[20,70],[55,40],[80,65]],"width":12,"color":"#257D92"}. Optional water (0..1) controls spread and dilution. Grain (grain, 0..1) controls paper texture.
Use closed=true to loop a stroke. Optional pressure is one number from 0 to 1 per point.
On a stroke add "repeat":{"count":8} for petals around its start, {"count":5,"step":[5,0]} for a row, or {"count":12,"along":[[15,80],[50,73],[85,80]],"variation":0.4} for grass along a guide. Count includes the first copy. Limit 256 strokes after expansion.

## Easy start: draw_scene
Use style ink (outlines) or hatch (pen shading) with optional ink_color and line_width. Default fill. For 2D combine rect, triangle and ellipse.
Send {"composition_id":"YOUR_ID","objects":[{"shape":"rect","width":4,"height":1},{"shape":"ellipse","relation":"above"}]}.
For 3D mix box, sphere, cylinder and cone. Try [{"shape":"cylinder","width":3,"height":1},{"shape":"sphere","relation":"above"}].
Use above, below, left_of, right_of, center, or (3D only) in_front_of and behind.
Target defaults to the previous object. Set id and target to branch. Use gap for spacing.
Each call fits a complete group. Set preview_only=true to calculate without drawing.
Returned center/top/bottom are pixel points, bounds are [left,top,right,bottom].
Use undo once before replacing a drawn group.

## Drawing Commands (used inside `draw`)

### Layer
- `layer_create` — `{"type":"layer_create","name":"bg","opacity":1.0}`
- `layer_select` — `{"type":"layer_select","layer":"bg"}`
- `layer_set_opacity` — `{"type":"layer_set_opacity","layer":"bg","opacity":0.5}`
- `layer_set_visible` — `{"type":"layer_set_visible","layer":"bg","visible":false}`
- `clear_layer` — `{"type":"clear_layer"}`

### Paint
- `stroke` — `{"type":"stroke","points":[[0,0],[100,100]],"brush":{"size":5,"color":"#ff0000"}}`
- `fill` — `{"type":"fill","color":"#ffffff","opacity":1.0}`
- `erase` — `{"type":"erase","points":[...],"size":10}`
- `scatter` — `{"type":"scatter","cx":100,"cy":100,"rx":50,"ry":50,"count":20,"brush":{...}}`
- `smudge` — `{"type":"smudge","points":[...],"size":10,"strength":0.5}`
- `bezier` — `{"type":"bezier","points":[...],"brush":{...}}`

### Shapes
- `rect` — `{"type":"rect","x":0,"y":0,"width":100,"height":50,"fill":"#2563EB","radius":8}`
- `ellipse` — `{"type":"ellipse","cx":100,"cy":100,"rx":50,"ry":30,"fill":"#ff0000"}`
- `line` — `{"type":"line","x1":0,"y1":0,"x2":100,"y2":100,"width":2,"color":"#000000"}`
- `arrow` — `{"type":"arrow","x1":0,"y1":0,"x2":100,"y2":100,"width":2,"color":"#000000"}`
- `polygon` — `{"type":"polygon","cx":100,"cy":100,"r":50,"sides":6,"fill":"#00ff00"}`

### Text
- `text` — `{"type":"text","x":100,"y":50,"text":"Hello","font_size":24,"color":"#000000","align":"center"}`
  - `align`: "left" (default), "center", or "right". When "center", x is the center point.
- `text_box` — `{"type":"text_box","x":0,"y":0,"width":200,"height":100,"text":"Wrapped text","font_size":16,"color":"#000000","align":"center"}`
  - Text box with word-wrapping and alignment within a bounding box.

### Path
- `fill_path` — `{"type":"fill_path","vertices":[[0,0],[100,0],[50,80]],"color":"#ffff00"}`
- `path_stroke` — `{"type":"path_stroke","segments":[{"move_to":{"x":0,"y":0}},{"line_to":{"x":100,"y":100}}],"brush":{...}}`
- `path_shape` — `{"type":"path_shape","segments":[...],"fill":"#f00","stroke":"#000000","stroke_width":2}`

### Image
- `image` — `{"type":"image","x":0,"y":0,"width":100,"height":100,"data":"<base64>"}`
- Or use asset_id: `{"type":"image","asset_id":"ast_001","x":0,"y":0,"width":100,"height":100}`

### Clip & Mask
- `clip_rect` — `{"type":"clip_rect","x":10,"y":10,"width":80,"height":80}`
- `clip_ellipse` — `{"type":"clip_ellipse","cx":50,"cy":50,"rx":40,"ry":40}`
- `clip_path` — `{"type":"clip_path","vertices":[...]}`
- `mask_image` — `{"type":"mask_image","x":0,"y":0,"width":100,"height":100,"data":"<base64>","invert":false}`
- `mask_layer` — `{"type":"mask_layer","layer":"mask_layer_name","invert":false}`

### Effects
- `gradient` — `{"type":"gradient","gradient_type":"linear","x1":0,"y1":0,"x2":100,"y2":100,"color_start":"#ff0000","color_end":"#0000ff"}`
- `shadow` — `{"type":"shadow","offset_x":4,"offset_y":4,"blur_radius":8,"color":"#000000","opacity":0.5}`
- `blur` — `{"type":"blur","radius":5}`
- `diffuse` — `{"type":"diffuse","steps":10,"strength":0.3}`
- `set_paper_grain` — `{"type":"set_paper_grain","grain":"medium","intensity":0.5}`

### Transform
- `translate` — `{"type":"translate","dx":10,"dy":20}`
- `rotate` — `{"type":"rotate","angle":45,"cx":50,"cy":50}`
- `scale` — `{"type":"scale","sx":2.0,"sy":2.0,"cx":50,"cy":50}`
- `flip` — `{"type":"flip","direction":"horizontal"}`

## Tips
- Use `return_image: true` in `draw` only when you need to visually inspect the result.
- Use `inspect_canvas` to check layer structure and pixel bounds without transferring image data.
- Multiple commands can be batched in a single `draw` call for efficiency.
- The `text` command now supports `align: "center"` — no need to use `text_box` just for centering.
"##;
        ok_json(json!({ "help": text }))
    }
}

#[tool_handler]
impl ServerHandler for StorySeedServer {
    fn get_info(&self) -> ServerInfo {
        let mut info = ServerInfo::default();
        info.capabilities = ServerCapabilities::builder().enable_tools().build();
        let version = option_env!("STORYSEED_RELEASE_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
        info.server_info = Implementation::new("storyseed", version);
        info.instructions = Some(
            "StorySeed: local drawing, animation and editing tools. Use get_media to inspect a shared edit before changing it.\n\n\
             **Start here**: call `help` for a full quick-start guide with all tools and drawing command examples.\n\n\
             Recommended workflow:\n\
             1. create_project or open_project\n\
             2. create_composition (optional starter for a ready-made editable example)\n\
             3. (optional) import_asset to get an asset_id\n\
             4. Use draw_scene for relative layout without coordinates, draw_curves for freehand painting, or draw for exact strokes.\n\
             5. save_project to persist source state\n\
             6. export_composition to write outputs under exports/\n\n\
             Tips:\n\
             - A single project can contain multiple compositions.\n\
             - Use asset_id in image commands to avoid repeating large base64 payloads.\n\
             - Use draw with return_image=false for speed.\n\
             - Use inspect_canvas for structural self-checking.\n\
             - The `text` command supports `align: \"center\"` for horizontal centering.\n\n\
             Export at native quality by default or request 2x or 4x supersampling."
                .into(),
        );
        info
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("voices")) {
        return speech::cli();
    }
    let server = StorySeedServer::new();
    let transport = rmcp::transport::stdio();
    let service = server.serve(transport).await?;
    service.waiting().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_sampling_accepts_all_supported_factors() {
        assert_eq!(export_factor(None).unwrap(), 1);
        for factor in [1, 2, 4] {
            assert_eq!(export_factor(Some(factor)).unwrap(), factor);
        }
        assert!(export_factor(Some(3)).is_err());
    }

    #[test]
    fn resolution_presets_are_native_and_rotatable() {
        for (name, width, height) in [
            ("1080p", 1920, 1080), ("2k", 2560, 1440),
            ("4k", 3840, 2160), ("8k", 7680, 4320),
            ("dci2k", 2048, 1080), ("dci4k", 4096, 2160), ("dci8k", 8192, 4320),
        ] {
            let mut args: CreateCompositionArgs = serde_json::from_value(json!({
                "name": "page", "resolution": name
            })).unwrap();
            assert_eq!(args.dimensions().unwrap(), (width, height));
            args.size.portrait = true;
            assert_eq!(args.dimensions().unwrap(), (height, width));
        }
    }

    #[test]
    fn resolution_rejects_partial_ambiguous_and_out_of_range_sizes() {
        let dimensions = |mut args: Value| {
            args["name"] = json!("page");
            serde_json::from_value::<CreateCompositionArgs>(args)?.dimensions()
        };
        assert_eq!(dimensions(json!({"width":8192,"height":1})).unwrap(), (8192, 1));
        for invalid in [
            json!({}), json!({"width": 1}), json!({"resolution": "16k"}),
            json!({"width": 0, "height": 2}), json!({"width":1,"height":8193}),
            json!({"resolution": "8k", "height": 4320}),
            json!({"resolution": "4k", "width": 3840, "height": 2160}),
            json!({"portrait":true,"width":120,"height":200}),
        ] {
            assert!(dimensions(invalid).is_err());
        }
    }

    fn temp_project_root(name: &str) -> PathBuf {
        let unique = format!(
            "{}-{}",
            name,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        std::env::temp_dir().join(unique)
    }

    fn tiny_png_base64() -> &'static str {
        use image::ImageEncoder;
        use std::sync::OnceLock;

        static PNG: OnceLock<String> = OnceLock::new();
        PNG.get_or_init(|| {
            let rgba = [0x33, 0x99, 0xFF, 0xFF];
            let mut bytes = Vec::new();
            image::codecs::png::PngEncoder::new(&mut bytes)
                .write_image(&rgba, 1, 1, image::ExtendedColorType::Rgba8)
                .unwrap();
            STANDARD.encode(bytes)
        })
    }

    #[test]
    fn project_roundtrip_preserves_multiple_compositions_and_assets() {
        let parent = temp_project_root("storyseed-project-roundtrip");
        fs::create_dir_all(&parent).unwrap();

        let mut state = ServerState::default();
        state
            .create_project("demo", parent.to_str().unwrap())
            .unwrap();
        state
            .create_composition(&CreateCompositionArgs {
                starter: None,
                edits: Default::default(),
                name: "Home".into(),
                size: CanvasSize {
                    width: Some(320),
                    height: Some(180),
                    ..Default::default()
                },
                dpi: Some(72),
                background: Some("#ffffff".into()),
                kind: Some("ui_screen".into()),
            })
            .unwrap();
        state
            .create_composition(&CreateCompositionArgs {
                starter: None,
                edits: Default::default(),
                name: "Details".into(),
                size: CanvasSize {
                    width: Some(320),
                    height: Some(180),
                    ..Default::default()
                },
                dpi: Some(72),
                background: Some("#f8fafc".into()),
                kind: Some("ui_screen".into()),
            })
            .unwrap();
        let asset = state
            .import_asset(&ImportAssetArgs {
                path: None,
                data_base64: Some(tiny_png_base64().into()),
                filename: Some("dot.png".into()),
                mime_type: Some("image/png".into()),
            })
            .unwrap();
        let asset_id = asset["asset_id"].as_str().unwrap().to_string();

        let commands = state
            .draw_commands(&[json!({
                "type": "image",
                "asset_id": asset_id,
                "x": 10.0,
                "y": 10.0,
                "width": 48.0,
                "height": 48.0,
                "opacity": 1.0
            })])
            .unwrap();
        state
            .store
            .get_mut("cmp_001")
            .unwrap()
            .apply_commands(&commands)
            .unwrap();
        state.save_current_project().unwrap();

        let mut reopened = ServerState::default();
        reopened
            .open_project(parent.join("demo").to_str().unwrap())
            .unwrap();

        let project = reopened.project().unwrap();
        assert_eq!(project.composition_order.len(), 2);
        assert_eq!(project.asset_order.len(), 1);
        let canvas = reopened.store.get("cmp_001").unwrap();
        assert!(canvas.inspect().command_count > 0);

        let _ = fs::remove_dir_all(parent);
    }

    #[test]
    fn export_filename_stays_under_exports() {
        assert!(validate_export_filename("poster.png").is_ok());
        assert!(validate_export_filename("nested/poster.png").is_ok());
        assert!(validate_export_filename("../poster.png").is_err());
        #[cfg(windows)]
        {
            assert!(validate_export_filename(r"\poster.png").is_err());
            assert!(validate_export_filename("C:poster.png").is_err());
        }
    }

    #[test]
    fn failed_draw_does_not_mutate_composition() {
        let parent = temp_project_root("storyseed-draw-transaction");
        fs::create_dir_all(&parent).unwrap();

        let mut state = ServerState::default();
        state
            .create_project("demo", parent.to_str().unwrap())
            .unwrap();
        state
            .create_composition(&CreateCompositionArgs {
                starter: None,
                edits: Default::default(),
                name: "Safe".into(),
                size: CanvasSize {
                    width: Some(320),
                    height: Some(180),
                    ..Default::default()
                },
                dpi: Some(72),
                background: Some("#ffffff".into()),
                kind: Some("poster".into()),
            })
            .unwrap();

        let commands = state
            .draw_commands(&[
                json!({
                    "type": "rect",
                    "x": 10.0,
                    "y": 10.0,
                    "width": 80.0,
                    "height": 40.0,
                    "fill": "#2563EB",
                    "stroke": null,
                    "stroke_width": 0.0,
                    "radius": 8.0,
                    "opacity": 1.0
                }),
                json!({
                    "type": "image",
                    "x": 20.0,
                    "y": 20.0,
                    "width": 40.0,
                    "height": 40.0,
                    "data": "not-base64",
                    "opacity": 1.0
                }),
            ])
            .unwrap();

        let err = state
            .apply_draw_transaction("cmp_001", &commands)
            .unwrap_err();
        assert!(err.to_string().contains("failed to decode image data"));
        let canvas = state.store.get("cmp_001").unwrap();
        assert_eq!(canvas.command_history().len(), 0);

        let _ = fs::remove_dir_all(parent);
    }
}
