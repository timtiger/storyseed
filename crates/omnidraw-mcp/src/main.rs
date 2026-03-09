use std::sync::Mutex;

use base64::{engine::general_purpose::STANDARD, Engine};
use omnidraw_core::{Canvas, CanvasInspect, CanvasStore, DrawCommand, ExportFormat};
use rmcp::{
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::*,
    schemars::{self, JsonSchema},
    tool, tool_handler, tool_router, ErrorData, ServerHandler, ServiceExt,
};
use serde::Deserialize;

// ---------------------------------------------------------------------------
// Tool argument types
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, JsonSchema)]
struct CreateCanvasArgs {
    /// Canvas width in pixels (1-8192)
    width: u32,
    /// Canvas height in pixels (1-8192)
    height: u32,
    /// Resolution in DPI (default: 72)
    dpi: Option<u32>,
    /// Background color "#RRGGBB" or "transparent" (default: transparent)
    background: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct DrawArgs {
    /// Canvas ID returned by create_canvas
    canvas_id: String,
    /// Array of drawing commands (JSON objects)
    commands: Vec<serde_json::Value>,
    /// If true, return the rendered image as base64 in the response (default: false).
    /// Set to true only when you need to SEE the current state. Omit for batch drawing.
    #[serde(default)]
    return_image: bool,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct CanvasIdArgs {
    /// Canvas ID
    canvas_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct UndoRedoArgs {
    /// Canvas ID
    canvas_id: String,
    /// Number of steps (default: 1)
    steps: Option<usize>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ExportArgs {
    /// Canvas ID
    canvas_id: String,
    /// Export format: "png", "jpeg", or "webp"
    format: String,
    /// JPEG quality 1-100 (default: 90)
    quality: Option<u8>,
    /// Supersampling factor for high-quality export: 1, 2, or 4 (default: 1)
    supersampling: Option<u8>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct SaveToFileArgs {
    /// Canvas ID
    canvas_id: String,
    /// Absolute file path to save to (e.g. "C:/Users/me/output.png").
    /// Format is inferred from extension: .png, .jpg/.jpeg, .webp
    path: String,
    /// JPEG quality 1-100 (default: 90). Only used for JPEG format.
    quality: Option<u8>,
    /// Supersampling factor for high-quality export: 1, 2, or 4 (default: 1)
    supersampling: Option<u8>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct SaveProjectArgs {
    /// Canvas ID
    canvas_id: String,
    /// Absolute file path to save the project to (e.g. "C:/Users/me/project.omnidraw").
    path: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct LoadProjectArgs {
    /// Absolute file path to load the project from (e.g. "C:/Users/me/project.omnidraw").
    path: String,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

type ToolResult = Result<CallToolResult, ErrorData>;

fn canvas_text(c: &Canvas) -> String {
    let names: Vec<&str> = c.layers.iter().map(|l| l.name.as_str()).collect();
    format!(
        "canvas_id={}, size={}x{}, dpi={}, revision={}, active_layer={}, layers=[{}]",
        c.id,
        c.width,
        c.height,
        c.dpi,
        c.revision,
        c.active_layer,
        names.join(", ")
    )
}

fn canvas_image(c: &Canvas) -> Content {
    let png = c.encode(ExportFormat::Png, None).unwrap_or_default();
    Content::image(STANDARD.encode(&png), "image/png")
}

fn ok_canvas(c: &Canvas) -> ToolResult {
    Ok(CallToolResult::success(vec![
        Content::text(canvas_text(c)),
        canvas_image(c),
    ]))
}

fn ok_canvas_text_only(c: &Canvas) -> ToolResult {
    Ok(CallToolResult::success(vec![Content::text(canvas_text(c))]))
}

fn inspect_canvas_text(ins: &CanvasInspect) -> String {
    let mut out = format!(
        "canvas_id={}, size={}x{}, dpi={}, revision={}, active_layer={}, command_count={}\nlayers:",
        ins.id, ins.width, ins.height, ins.dpi, ins.revision, ins.active_layer, ins.command_count
    );
    for l in &ins.layers {
        let bounds_str = match &l.bounds {
            Some(b) => format!("[{},{},{},{}]", b[0], b[1], b[2], b[3]),
            None => "empty".to_string(),
        };
        out.push_str(&format!(
            "\n  name={}, opacity={:.2}, visible={}, non_empty_px={}, bounds={}",
            l.name, l.opacity, l.visible, l.non_empty_pixels, bounds_str
        ));
    }
    out
}

fn err_result(msg: impl std::fmt::Display) -> ToolResult {
    Ok(CallToolResult::error(vec![Content::text(msg.to_string())]))
}

fn format_from_path(path: &str) -> Result<ExportFormat, String> {
    let lower = path.to_lowercase();
    if lower.ends_with(".png") {
        Ok(ExportFormat::Png)
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        Ok(ExportFormat::Jpeg)
    } else if lower.ends_with(".webp") {
        Ok(ExportFormat::Webp)
    } else {
        Err(format!(
            "unsupported extension in '{}' — use .png, .jpg, or .webp",
            path
        ))
    }
}

// ---------------------------------------------------------------------------
// Server
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct OmniDrawServer {
    store: std::sync::Arc<Mutex<CanvasStore>>,
    tool_router: ToolRouter<Self>,
}

#[tool_router]
impl OmniDrawServer {
    fn new() -> Self {
        Self {
            store: std::sync::Arc::new(Mutex::new(CanvasStore::new())),
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        name = "create_canvas",
        description = "Create a new drawing canvas. Returns canvas_id."
    )]
    fn create_canvas(&self, Parameters(args): Parameters<CreateCanvasArgs>) -> ToolResult {
        if args.width == 0 || args.height == 0 || args.width > 8192 || args.height > 8192 {
            return err_result("width and height must be 1-8192");
        }
        let mut store = self.store.lock().unwrap();
        match store.create(
            args.width,
            args.height,
            args.dpi.unwrap_or(72),
            args.background.as_deref(),
        ) {
            Ok(c) => ok_canvas_text_only(c),
            Err(e) => err_result(e),
        }
    }

    #[tool(
        name = "draw",
        description = "Execute drawing commands on a canvas. Each command is a JSON object with a \"type\" field.\n\nPaint commands: stroke, fill, erase, scatter, fill_path, bezier, smudge\nEffect commands: diffuse, set_paper_grain\nVector/text: text, text_box, rect, ellipse, line, arrow, polygon\nPath commands: path_stroke, path_shape  (use segments: [{\"type\":\"move_to\",\"x\":0,\"y\":0},{\"type\":\"line_to\",\"x\":100,\"y\":100},{\"type\":\"cubic_to\",\"cx1\":...,\"cy1\":...,\"cx2\":...,\"cy2\":...,\"x\":...,\"y\":...},{\"type\":\"close\"}])\nImage: {\"type\":\"image\",\"x\":0,\"y\":0,\"width\":200,\"height\":200,\"data\":\"<base64>\",\"opacity\":1.0}\nClip commands: clip_rect, clip_ellipse, clip_path  (destructively clip active layer alpha)\nMask commands: mask_image, mask_layer  (multiply active layer alpha by mask)\nLayer commands: layer_create, layer_select, layer_set_opacity, layer_set_visible, clear_layer\nTransform commands: translate, rotate, scale, flip\n\nText supports Chinese (Simplified) characters automatically via embedded Noto Sans SC.\n\nSet return_image=true only when you need to visually inspect the result. Use inspect_canvas for structural scene info."
    )]
    fn draw(&self, Parameters(args): Parameters<DrawArgs>) -> ToolResult {
        let commands: Vec<DrawCommand> = match args
            .commands
            .iter()
            .map(|v| serde_json::from_value(v.clone()))
            .collect::<Result<Vec<_>, _>>()
        {
            Ok(cmds) => cmds,
            Err(e) => return err_result(format!("invalid command: {e}")),
        };

        let mut store = self.store.lock().unwrap();
        let canvas = match store.get_mut(&args.canvas_id) {
            Ok(c) => c,
            Err(e) => return err_result(e),
        };

        if let Err(e) = canvas.apply_commands(&commands) {
            return err_result(format!("draw failed: {e}"));
        }

        if args.return_image {
            ok_canvas(canvas)
        } else {
            ok_canvas_text_only(canvas)
        }
    }

    #[tool(
        name = "get_canvas",
        description = "Get the current state and rendered image of a canvas (returns base64 image)."
    )]
    fn get_canvas(&self, Parameters(args): Parameters<CanvasIdArgs>) -> ToolResult {
        let store = self.store.lock().unwrap();
        match store.get(&args.canvas_id) {
            Ok(c) => ok_canvas(c),
            Err(e) => err_result(e),
        }
    }

    #[tool(
        name = "undo",
        description = "Undo the last drawing operation(s) on a canvas."
    )]
    fn undo(&self, Parameters(args): Parameters<UndoRedoArgs>) -> ToolResult {
        let mut store = self.store.lock().unwrap();
        let canvas = match store.get_mut(&args.canvas_id) {
            Ok(c) => c,
            Err(e) => return err_result(e),
        };
        if let Err(e) = canvas.undo(args.steps.unwrap_or(1)) {
            return err_result(e);
        }
        ok_canvas_text_only(canvas)
    }

    #[tool(
        name = "redo",
        description = "Redo a previously undone operation on a canvas."
    )]
    fn redo(&self, Parameters(args): Parameters<UndoRedoArgs>) -> ToolResult {
        let mut store = self.store.lock().unwrap();
        let canvas = match store.get_mut(&args.canvas_id) {
            Ok(c) => c,
            Err(e) => return err_result(e),
        };
        if let Err(e) = canvas.redo(args.steps.unwrap_or(1)) {
            return err_result(e);
        }
        ok_canvas_text_only(canvas)
    }

    #[tool(
        name = "export",
        description = "Export a canvas as base64 image in the specified format (png, jpeg, webp). For large canvases, prefer save_to_file instead."
    )]
    fn export(&self, Parameters(args): Parameters<ExportArgs>) -> ToolResult {
        let format = match args.format.as_str() {
            "png" => ExportFormat::Png,
            "jpeg" | "jpg" => ExportFormat::Jpeg,
            "webp" => ExportFormat::Webp,
            _ => return err_result("format must be png, jpeg, or webp"),
        };
        let supersampling = args.supersampling.unwrap_or(match format {
            ExportFormat::Png => 2,
            ExportFormat::Jpeg | ExportFormat::Webp => 1,
        });
        let mime = match format {
            ExportFormat::Png => "image/png",
            ExportFormat::Jpeg => "image/jpeg",
            ExportFormat::Webp => "image/webp",
        };

        let store = self.store.lock().unwrap();
        let canvas = match store.get(&args.canvas_id) {
            Ok(c) => c,
            Err(e) => return err_result(e),
        };

        match canvas.encode_with_supersampling(format, args.quality, Some(supersampling)) {
            Ok(bytes) => Ok(CallToolResult::success(vec![
                Content::text(format!(
                    "exported canvas_id={}, format={}, size={}x{}, supersampling={}x",
                    canvas.id,
                    args.format,
                    canvas.width,
                    canvas.height,
                    supersampling
                )),
                Content::image(STANDARD.encode(&bytes), mime),
            ])),
            Err(e) => err_result(format!("export failed: {e}")),
        }
    }

    #[tool(
        name = "save_to_file",
        description = "Save a canvas to a file on disk. Format is inferred from the file extension (.png, .jpg, .webp). This is MUCH faster than export for large canvases because it avoids base64 encoding and transfer."
    )]
    fn save_to_file(&self, Parameters(args): Parameters<SaveToFileArgs>) -> ToolResult {
        let format = match format_from_path(&args.path) {
            Ok(f) => f,
            Err(e) => return err_result(e),
        };
        let supersampling = args.supersampling.unwrap_or(match format {
            ExportFormat::Png => 2,
            ExportFormat::Jpeg | ExportFormat::Webp => 1,
        });

        let store = self.store.lock().unwrap();
        let canvas = match store.get(&args.canvas_id) {
            Ok(c) => c,
            Err(e) => return err_result(e),
        };

        let bytes = match canvas.encode_with_supersampling(format, args.quality, Some(supersampling)) {
            Ok(b) => b,
            Err(e) => return err_result(format!("encode failed: {e}")),
        };

        if let Some(parent) = std::path::Path::new(&args.path).parent() {
            if !parent.exists() {
                if let Err(e) = std::fs::create_dir_all(parent) {
                    return err_result(format!("cannot create directory: {e}"));
                }
            }
        }

        match std::fs::write(&args.path, &bytes) {
            Ok(()) => Ok(CallToolResult::success(vec![Content::text(format!(
                "saved canvas_id={} to '{}' ({} bytes, {}x{})",
                canvas.id,
                args.path,
                bytes.len(),
                canvas.width,
                canvas.height
            ))])),
            Err(e) => err_result(format!("write failed: {e}")),
        }
    }

    #[tool(
        name = "list_canvases",
        description = "List all open canvases with their IDs and dimensions."
    )]
    fn list_canvases(&self) -> ToolResult {
        let store = self.store.lock().unwrap();
        let list = store.list();
        if list.is_empty() {
            return Ok(CallToolResult::success(vec![Content::text(
                "no canvases open",
            )]));
        }
        let lines: Vec<String> = list
            .iter()
            .map(|c| {
                let layer_names: Vec<&str> = c.layers.iter().map(|l| l.name.as_str()).collect();
                format!(
                    "  {} ({}x{}, rev={}, layers=[{}])",
                    c.id,
                    c.width,
                    c.height,
                    c.revision,
                    layer_names.join(", ")
                )
            })
            .collect();
        Ok(CallToolResult::success(vec![Content::text(format!(
            "{} canvas(es):\n{}",
            list.len(),
            lines.join("\n")
        ))]))
    }

    #[tool(
        name = "save_project",
        description = "Save a canvas as an .omnidraw project file. Preserves all layers, pixel data (compressed), and full command history. The project can be reopened later with load_project to continue editing."
    )]
    fn save_project(&self, Parameters(args): Parameters<SaveProjectArgs>) -> ToolResult {
        let store = self.store.lock().unwrap();
        let canvas = match store.get(&args.canvas_id) {
            Ok(c) => c,
            Err(e) => return err_result(e),
        };

        if let Some(parent) = std::path::Path::new(&args.path).parent() {
            if !parent.exists() {
                if let Err(e) = std::fs::create_dir_all(parent) {
                    return err_result(format!("cannot create directory: {e}"));
                }
            }
        }

        match canvas.save_project(&args.path) {
            Ok(()) => {
                let file_size = std::fs::metadata(&args.path)
                    .map(|m| m.len())
                    .unwrap_or(0);
                let history_len = canvas.command_history().len();
                Ok(CallToolResult::success(vec![Content::text(format!(
                    "saved project canvas_id={} to '{}' ({} bytes, {} layers, {} commands in history)",
                    canvas.id, args.path, file_size,
                    canvas.layers.len(), history_len
                ))]))
            }
            Err(e) => err_result(format!("save_project failed: {e}")),
        }
    }

    #[tool(
        name = "load_project",
        description = "Load a canvas from an .omnidraw project file. Restores all layers, pixel data, and command history. Returns the new canvas_id."
    )]
    fn load_project(&self, Parameters(args): Parameters<LoadProjectArgs>) -> ToolResult {
        match Canvas::load_project(&args.path) {
            Ok(canvas) => {
                let info_text = format!(
                    "loaded project from '{}': canvas_id={}, size={}x{}, {} layers, {} commands in history",
                    args.path, canvas.id, canvas.width, canvas.height,
                    canvas.layers.len(), canvas.command_history().len()
                );
                let mut store = self.store.lock().unwrap();
                store.insert(canvas);
                Ok(CallToolResult::success(vec![Content::text(info_text)]))
            }
            Err(e) => err_result(format!("load_project failed: {e}")),
        }
    }

    #[tool(
        name = "inspect_canvas",
        description = "Return structured canvas inspection data: size, revision, command_count, active_layer, and per-layer visibility/non-empty pixel count/bounds. Use this instead of get_canvas when you need scene structure rather than pixels."
    )]
    fn inspect_canvas(&self, Parameters(args): Parameters<CanvasIdArgs>) -> ToolResult {
        let store = self.store.lock().unwrap();
        match store.get(&args.canvas_id) {
            Ok(c) => {
                let ins = c.inspect();
                Ok(CallToolResult::success(vec![Content::text(inspect_canvas_text(&ins))]))
            }
            Err(e) => err_result(e),
        }
    }

    #[tool(
        name = "close_canvas",
        description = "Close a canvas and free its memory."
    )]
    fn close_canvas(&self, Parameters(args): Parameters<CanvasIdArgs>) -> ToolResult {
        let mut store = self.store.lock().unwrap();
        if store.remove(&args.canvas_id) {
            Ok(CallToolResult::success(vec![Content::text(format!(
                "closed canvas_id={}",
                args.canvas_id
            ))]))
        } else {
            err_result(format!("canvas not found: {}", args.canvas_id))
        }
    }
}

#[tool_handler]
impl ServerHandler for OmniDrawServer {
    fn get_info(&self) -> ServerInfo {
        let mut info = ServerInfo::default();
        info.capabilities = ServerCapabilities::builder().enable_tools().build();
        info.server_info = Implementation::new("omnidraw", env!("CARGO_PKG_VERSION"));
        info.instructions = Some(
            "OmniDraw: AI drawing engine via MCP.\n\n\
             Workflow:\n\
             1. create_canvas — get a canvas_id\n\
             2. draw — send drawing commands (stroke, fill, scatter, etc.)\n\
             3. save_to_file — save result to disk\n\
             4. (optional) get_canvas — view current state as image\n\n\
             Tips:\n\
             - Use draw with return_image=false (default) for speed; only set true when you need to see progress.\n\
             - Use save_to_file instead of export for large canvases.\n\
             - Points format: [x, y, pressure] or [x, y, pressure, opacity].\n\
             - Pressure 0-1 controls brush size; opacity 0-1 per-point overrides brush opacity.\n\
             - Batch multiple commands in a single draw call for best performance."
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
