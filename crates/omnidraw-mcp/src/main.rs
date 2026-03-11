mod license;

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use anyhow::Context;
use base64::{engine::general_purpose::STANDARD, Engine};
use license::{LicenseManager, LicenseTier, ProFeature};
use omnidraw_core::{Canvas, CanvasInspect, CanvasStore, DrawCommand, ExportFormat};
use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::*,
    schemars::{self, JsonSchema},
    tool, tool_handler, tool_router, ErrorData, ServerHandler, ServiceExt,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const FREE_TIER_MAX_COMPOSITIONS: usize = 2;

// ---------------------------------------------------------------------------
// Tool argument types
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
struct CreateProjectArgs {
    /// Stable project name. Also used as the directory name under parent_dir.
    project_name: String,
    /// Parent directory where OmniDraw will create <parent_dir>/<project_name>/.
    parent_dir: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct OpenProjectArgs {
    /// Absolute project root containing project.omnidraw, assets/, and exports/.
    project_root: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct CreateCompositionArgs {
    /// Human-readable composition name.
    name: String,
    /// Canvas width in pixels (1-8192).
    width: u32,
    /// Canvas height in pixels (1-8192).
    height: u32,
    /// Resolution in DPI (default: 72).
    dpi: Option<u32>,
    /// Background color "#RRGGBB" or "transparent" (default: transparent).
    background: Option<String>,
    /// Optional product-level type such as "ui_screen", "poster", or "keyframe".
    kind: Option<String>,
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
    /// Supersampling factor for high-quality export: 1, 2, or 4 (default: by format).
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
    /// Supersampling factor for high-quality export: 1, 2, or 4 (default: by format).
    supersampling: Option<u8>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ImportAssetArgs {
    /// Absolute file path to import and copy into assets/.
    path: Option<String>,
    /// Base64-encoded asset payload. Use this instead of path when the caller already has bytes.
    #[serde(alias = "data", alias = "base64")]
    data_base64: Option<String>,
    /// Optional filename. Recommended for base64 imports so OmniDraw can infer the extension.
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct AssetRecord {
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
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ProjectFile {
    format_version: String,
    project_name: String,
    compositions: Vec<ProjectCompositionFile>,
    assets: Vec<AssetRecord>,
}

#[derive(Debug, Clone)]
struct ProjectContext {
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
        let project_file = project_root.join("project.omnidraw");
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
        let project_file = root.join("project.omnidraw");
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
            store.insert(canvas);
            composition_order.push(entry.composition_id.clone());
            compositions.insert(
                entry.composition_id.clone(),
                CompositionMeta {
                    composition_id: entry.composition_id,
                    name: entry.name,
                    kind: entry.kind,
                },
            );
        }

        let mut asset_order = Vec::new();
        let mut assets = HashMap::new();
        for asset in file.assets {
            asset_order.push(asset.asset_id.clone());
            assets.insert(asset.asset_id.clone(), asset);
        }

        self.store = store;
        self.project = Some(ProjectContext {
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
        validate_canvas_size(args.width, args.height)?;
        let composition_id = self.next_composition_id()?;
        let mut canvas = Canvas::new(
            args.width,
            args.height,
            args.dpi.unwrap_or(72),
            args.background.as_deref(),
        )?;
        canvas.id = composition_id.clone();
        self.store.insert(canvas);

        let meta = CompositionMeta {
            composition_id: composition_id.clone(),
            name: args.name.clone(),
            kind: args.kind.clone(),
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
        let project = self.project()?;
        let source_count =
            usize::from(args.path.is_some()) + usize::from(args.data_base64.is_some());
        if source_count != 1 {
            anyhow::bail!("provide exactly one of path or data_base64");
        }

        let asset_id = self.next_asset_id()?;
        let bytes = if let Some(path) = &args.path {
            fs::read(path).with_context(|| format!("cannot read asset path '{path}'"))?
        } else {
            STANDARD
                .decode(normalize_base64_input(args.data_base64.as_deref().unwrap()))
                .context("invalid base64 asset payload")?
        };

        let original_filename = resolve_original_filename(args, &asset_id)?;
        let extension =
            infer_extension(&original_filename, args.mime_type.as_deref()).unwrap_or("bin");
        let stem = sanitize_stem(
            Path::new(&original_filename)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("asset"),
        );
        let stored_filename = format!("{asset_id}-{stem}.{extension}");
        let stored_relative_path = format!("assets/{stored_filename}");
        let stored_path = project.assets_dir.join(&stored_filename);
        fs::write(&stored_path, &bytes)
            .with_context(|| format!("cannot write '{}'", stored_path.display()))?;

        let mime_type = args
            .mime_type
            .clone()
            .or_else(|| mime_from_extension(extension).map(str::to_string));

        let record = AssetRecord {
            asset_id: asset_id.clone(),
            original_filename,
            stored_relative_path,
            mime_type,
            size_bytes: bytes.len() as u64,
        };

        let project = self.project_mut()?;
        project.asset_order.push(asset_id.clone());
        project.assets.insert(asset_id.clone(), record.clone());

        self.save_current_project()?;
        Ok(asset_json(&record))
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
            format_version: "1".to_string(),
            project_name: project.project_name.clone(),
            compositions,
            assets,
        };
        let data = serde_json::to_vec_pretty(&file)?;
        fs::write(&project.project_file, &data)?;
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
        let factor = supersampling.unwrap_or(default_supersampling(format));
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
        let factor = supersampling.unwrap_or(default_supersampling(format));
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
    json!({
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
    })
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

fn default_supersampling(format: ExportFormat) -> u8 {
    match format {
        ExportFormat::Png => 2,
        ExportFormat::Jpeg | ExportFormat::Webp => 1,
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
    if path.is_absolute() {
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
        _ => None,
    }
}

fn mime_from_extension(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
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
struct OmniDrawServer {
    state: std::sync::Arc<Mutex<ServerState>>,
    license: std::sync::Arc<LicenseManager>,
    tool_router: ToolRouter<Self>,
}

impl OmniDrawServer {
    fn require_pro(&self, feature: ProFeature) -> Option<ToolResult> {
        if self.license.current_tier().allows(feature) {
            None
        } else {
            Some(err_result(LicenseTier::upgrade_message(feature)))
        }
    }
}

#[tool_router]
impl OmniDrawServer {
    fn new() -> Self {
        let license = std::sync::Arc::new(LicenseManager::from_env());
        eprintln!(
            "[omnidraw] license provider={} tier={:?}",
            license.provider_name(),
            license.current_tier()
        );
        Self {
            state: std::sync::Arc::new(Mutex::new(ServerState::default())),
            license,
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        name = "create_project",
        description = "Create a new OmniDraw project under parent_dir/project_name. Initializes project.omnidraw, assets/, and exports/. A project must be open before you can create compositions or import assets."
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
        description = "Open an existing OmniDraw project root. Restores all compositions into the current session and reuses the project's assets/ and exports/ directories. [Pro]"
    )]
    fn open_project(&self, Parameters(args): Parameters<OpenProjectArgs>) -> ToolResult {
        if let Some(r) = self.require_pro(ProFeature::OpenProject) {
            return r;
        }
        let mut state = self.state.lock().unwrap();
        match state.open_project(&args.project_root) {
            Ok(value) => ok_json(value),
            Err(e) => err_result(format!("open_project failed: {e}")),
        }
    }

    #[tool(
        name = "get_project_info",
        description = "Return the current project root, project file, assets/ and exports/ directories, plus the current compositions, assets, and license tier."
    )]
    fn get_project_info(&self) -> ToolResult {
        let state = self.state.lock().unwrap();
        match state.project_info_json() {
            Ok(mut value) => {
                if let Some(obj) = value.as_object_mut() {
                    obj.insert(
                        "license_tier".to_string(),
                        json!(format!("{:?}", self.license.current_tier()).to_lowercase()),
                    );
                }
                ok_json(value)
            }
            Err(e) => err_result(e),
        }
    }

    #[tool(
        name = "save_project",
        description = "Persist the current project to project.omnidraw inside the current project root. Saves every composition together with the current asset registry. [Pro]"
    )]
    fn save_project(&self) -> ToolResult {
        if let Some(r) = self.require_pro(ProFeature::SaveProject) {
            return r;
        }
        let state = self.state.lock().unwrap();
        match state.save_current_project() {
            Ok(value) => ok_json(value),
            Err(e) => err_result(format!("save_project failed: {e}")),
        }
    }

    #[tool(
        name = "create_composition",
        description = "Create a new editable composition inside the current project. Returns a stable composition_id that all draw/inspect/export tools use. Free tier limited to 2 compositions."
    )]
    fn create_composition(
        &self,
        Parameters(args): Parameters<CreateCompositionArgs>,
    ) -> ToolResult {
        let tier = self.license.current_tier();
        if tier == LicenseTier::Free {
            let state = self.state.lock().unwrap();
            if let Ok(project) = state.project() {
                if project.composition_order.len() >= FREE_TIER_MAX_COMPOSITIONS {
                    return err_result(format!(
                        "Free tier allows at most {} compositions. {}",
                        FREE_TIER_MAX_COMPOSITIONS,
                        LicenseTier::upgrade_message(ProFeature::UnlimitedCompositions)
                    ));
                }
            }
            drop(state);
        }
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
        description = "Import an external asset into the current project's assets/ directory. Provide either path or data_base64. Returns an asset_id that image commands can reference via asset_id. [Pro]"
    )]
    fn import_asset(&self, Parameters(args): Parameters<ImportAssetArgs>) -> ToolResult {
        if let Some(r) = self.require_pro(ProFeature::ImportAsset) {
            return r;
        }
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
        description = "Get the current rendered image of a composition together with its metadata."
    )]
    fn get_canvas(&self, Parameters(args): Parameters<CompositionIdArgs>) -> ToolResult {
        let state = self.state.lock().unwrap();
        let canvas = match state.store.get(&args.composition_id) {
            Ok(canvas) => canvas,
            Err(e) => return err_result(e),
        };
        match state.composition_info_json(&args.composition_id) {
            Ok(value) => ok_json_with_image(value, canvas_image(canvas)),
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
        description = "Export a composition as a base64 image in the specified format (png, jpeg, webp). Prefer export_composition for large outputs that should be saved directly under exports/. Supersampling > 1 requires Pro."
    )]
    fn export(&self, Parameters(args): Parameters<ExportArgs>) -> ToolResult {
        if args.supersampling.unwrap_or(1) > 1 {
            if let Some(r) = self.require_pro(ProFeature::Supersampling) {
                return r;
            }
        }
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
        description = "Save a rendered composition under the current project's exports/ directory. The filename must be relative to exports/ and its extension determines the output format. [Pro]"
    )]
    fn export_composition(
        &self,
        Parameters(args): Parameters<ExportCompositionArgs>,
    ) -> ToolResult {
        if let Some(r) = self.require_pro(ProFeature::ExportComposition) {
            return r;
        }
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
        name = "help",
        description = "Show a quick-start guide and list all available MCP tools and drawing commands with usage examples."
    )]
    fn help(&self) -> ToolResult {
        let text = r##"# OmniDraw Quick-Start Guide

## Workflow
1. `create_project` — create a new project folder
2. `create_composition` — create a canvas (width × height)
3. `draw` — execute drawing commands on the composition
4. `get_canvas` / `inspect_canvas` — preview or inspect the result
5. `export` / `export_composition` — export to PNG/JPEG/WebP

## MCP Tools

| Tool | Description |
|---|---|
| `create_project` | Create a new project folder with project.omnidraw, assets/, exports/ |
| `open_project` | Open an existing project [Pro] |
| `get_project_info` | Show current project info |
| `save_project` | Persist project to disk [Pro] |
| `create_composition` | Create a new canvas |
| `list_compositions` | List all compositions |
| `get_composition_info` | Get composition metadata |
| `rename_composition` | Rename a composition |
| `delete_composition` | Delete a composition |
| `import_asset` | Import an image asset [Pro] |
| `list_assets` | List imported assets |
| `get_asset_info` | Get asset metadata |
| `draw` | Execute drawing commands |
| `get_canvas` | Get rendered image + metadata |
| `inspect_canvas` | Get structural state (layers, bounds) |
| `undo` / `redo` | Undo/redo operations |
| `export` | Export as base64 image |
| `export_composition` | Save to exports/ directory [Pro] |
| `help` | This help guide |

## Drawing Commands (used inside `draw`)

### Layer
- `layer_create` — `{"type":"layer_create","name":"bg","opacity":1.0}`
- `layer_select` — `{"type":"layer_select","layer":"bg"}`
- `layer_set_opacity` — `{"type":"layer_set_opacity","layer":"bg","opacity":0.5}`
- `layer_set_visible` — `{"type":"layer_set_visible","layer":"bg","visible":false}`
- `clear_layer` — `{"type":"clear_layer"}`

### Paint
- `stroke` — `{"type":"stroke","points":[{"x":0,"y":0},{"x":100,"y":100}],"brush":{"size":5,"color":"#ff0000"}}`
- `fill` — `{"type":"fill","color":"#ffffff","opacity":1.0}`
- `erase` — `{"type":"erase","points":[...],"size":10}`
- `scatter` — `{"type":"scatter","cx":100,"cy":100,"rx":50,"ry":50,"count":20,"brush":{...}}`
- `smudge` — `{"type":"smudge","points":[...],"size":10,"strength":0.5}`
- `bezier` — `{"type":"bezier","points":[...],"brush":{...}}`

### Shapes
- `rect` — `{"type":"rect","x":0,"y":0,"width":100,"height":50,"fill":"#2563EB","radius":8}`
- `ellipse` — `{"type":"ellipse","cx":100,"cy":100,"rx":50,"ry":30,"fill":"#ff0000"}`
- `line` — `{"type":"line","x1":0,"y1":0,"x2":100,"y2":100,"width":2,"color":"#000"}`
- `arrow` — `{"type":"arrow","x1":0,"y1":0,"x2":100,"y2":100,"width":2,"color":"#000"}`
- `polygon` — `{"type":"polygon","cx":100,"cy":100,"r":50,"sides":6,"fill":"#00ff00"}`

### Text
- `text` — `{"type":"text","x":100,"y":50,"text":"Hello","font_size":24,"color":"#000","align":"center"}`
  - `align`: "left" (default), "center", or "right". When "center", x is the center point.
- `text_box` — `{"type":"text_box","x":0,"y":0,"width":200,"height":100,"text":"Wrapped text","font_size":16,"color":"#000","align":"center"}`
  - Text box with word-wrapping and alignment within a bounding box.

### Path
- `fill_path` — `{"type":"fill_path","vertices":[{"x":0,"y":0},{"x":100,"y":0},{"x":50,"y":80}],"color":"#ff0"}`
- `path_stroke` — `{"type":"path_stroke","segments":[{"move_to":{"x":0,"y":0}},{"line_to":{"x":100,"y":100}}],"brush":{...}}`
- `path_shape` — `{"type":"path_shape","segments":[...],"fill":"#f00","stroke":"#000","stroke_width":2}`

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
impl ServerHandler for OmniDrawServer {
    fn get_info(&self) -> ServerInfo {
        let mut info = ServerInfo::default();
        info.capabilities = ServerCapabilities::builder().enable_tools().build();
        info.server_info = Implementation::new("omnidraw", env!("CARGO_PKG_VERSION"));
        info.instructions = Some(
            "OmniDraw: AI drawing engine with project-aware MCP tools.\n\n\
             **Start here**: call `help` for a full quick-start guide with all tools and drawing command examples.\n\n\
             Recommended workflow:\n\
             1. create_project or open_project [Pro]\n\
             2. create_composition\n\
             3. (optional) import_asset to get an asset_id [Pro]\n\
             4. draw on a composition_id\n\
             5. save_project to persist source state [Pro]\n\
             6. export_composition to write outputs under exports/ [Pro]\n\n\
             Tips:\n\
             - A single project can contain multiple compositions.\n\
             - Use asset_id in image commands to avoid repeating large base64 payloads.\n\
             - Use draw with return_image=false for speed.\n\
             - Use inspect_canvas for structural self-checking.\n\
             - The `text` command supports `align: \"center\"` for horizontal centering.\n\n\
             License:\n\
             - Tools marked [Pro] require OMNIDRAW_LICENSE_KEY in env.\n\
             - Free tier: create_project, create_composition (max 2), draw, inspect, undo/redo, export (no supersampling).\n\
             - Pro tier: all tools, unlimited compositions, import_asset, save/open project, export_composition, supersampling."
                .into(),
        );
        info
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let server = OmniDrawServer::new();
    let transport = rmcp::transport::stdio();
    let service = server.serve(transport).await?;
    service.waiting().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let parent = temp_project_root("omnidraw-project-roundtrip");
        fs::create_dir_all(&parent).unwrap();

        let mut state = ServerState::default();
        state
            .create_project("demo", parent.to_str().unwrap())
            .unwrap();
        state
            .create_composition(&CreateCompositionArgs {
                name: "Home".into(),
                width: 320,
                height: 180,
                dpi: Some(72),
                background: Some("#ffffff".into()),
                kind: Some("ui_screen".into()),
            })
            .unwrap();
        state
            .create_composition(&CreateCompositionArgs {
                name: "Details".into(),
                width: 320,
                height: 180,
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
    }

    #[test]
    fn failed_draw_does_not_mutate_composition() {
        let parent = temp_project_root("omnidraw-draw-transaction");
        fs::create_dir_all(&parent).unwrap();

        let mut state = ServerState::default();
        state
            .create_project("demo", parent.to_str().unwrap())
            .unwrap();
        state
            .create_composition(&CreateCompositionArgs {
                name: "Safe".into(),
                width: 320,
                height: 180,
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
