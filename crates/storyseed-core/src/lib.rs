mod fur;
mod graphite;
mod lighting;
mod paper;
mod preview;
pub mod review;
mod watercolor;
use std::collections::HashMap;
use std::io::Cursor;

use base64::Engine as _;
use image::{
    codecs::jpeg::JpegEncoder, codecs::png::PngEncoder, codecs::webp::WebPEncoder, ColorType,
    ImageEncoder,
};
use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;
use uuid::Uuid;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, Error)]
pub enum StorySeedError {
    #[error("canvas not found: {0}")]
    CanvasNotFound(String),
    #[error("layer not found: {0}")]
    LayerNotFound(String),
    #[error("no layers on canvas")]
    NoLayers,
    #[error("stroke requires at least one point")]
    EmptyStroke,
    #[error("invalid color: {0}")]
    InvalidColor(String),
}

// ---------------------------------------------------------------------------
// Public types — Brush
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrushType {
    Round,
    Flat,
    Fan,
    Texture,
}

impl Default for BrushType {
    fn default() -> Self {
        Self::Round
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrushTexture {
    None,
    Pencil,
    Charcoal,
    Chalk,
    Spray,
    Bristle,
}

impl Default for BrushTexture {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    Normal,
    Multiply,
    Screen,
    Overlay,
    SoftLight,
    ColorDodge,
    ColorBurn,
}

impl Default for BlendMode {
    fn default() -> Self {
        Self::Normal
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Brush {
    #[serde(default = "BrushType::default")]
    pub r#type: BrushType,
    pub size: f32,
    #[serde(default = "default_hardness")]
    pub hardness: f32,
    #[serde(default = "default_one")]
    pub opacity: f32,
    pub color: String,
    #[serde(default = "default_spacing")]
    pub spacing: f32,
    #[serde(default = "default_one")]
    pub flow: f32,
    #[serde(default)]
    pub blend_mode: BlendMode,
    #[serde(default)]
    pub angle: f32,
    #[serde(default)]
    pub size_jitter: f32,
    #[serde(default)]
    pub opacity_jitter: f32,
    #[serde(default)]
    pub texture: BrushTexture,
    /// End color for gradient strokes. When set, color interpolates from `color` to `color_end` along the path.
    #[serde(default)]
    pub color_end: Option<String>,
    /// End size for tapered strokes. When set, size interpolates from `size` to `size_end` along the path.
    #[serde(default)]
    pub size_end: Option<f32>,
    /// Wetness 0.0-1.0: how much the brush picks up existing color from the layer.
    /// 0 = dry (normal), 1 = fully wet (smears existing paint).
    #[serde(default)]
    pub wetness: f32,
    /// Custom brush tip image (base64-encoded PNG, grayscale).
    /// White pixels = full opacity, black = transparent.
    /// When set, replaces the default circular falloff.
    #[serde(default)]
    pub tip_image: Option<String>,
    /// When true, brush angle automatically follows the stroke direction.
    /// `angle` becomes an offset added to the path tangent angle.
    #[serde(default)]
    pub angle_follow_stroke: bool,
    /// Position jitter 0.0-1.0: random perpendicular offset per stamp.
    /// Offset magnitude = position_jitter * current_radius.
    #[serde(default)]
    pub position_jitter: f32,
}

// ---------------------------------------------------------------------------
// Public types — Paper grain
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaperGrainType {
    None,
    /// Fine grain — smooth watercolor paper
    Fine,
    /// Medium grain — standard drawing paper
    Medium,
    /// Coarse grain — rough textured paper
    Coarse,
    /// Canvas weave pattern
    Canvas,
}

impl Default for PaperGrainType {
    fn default() -> Self {
        Self::None
    }
}

fn default_hardness() -> f32 {
    1.0
}
fn default_one() -> f32 {
    1.0
}
fn default_spacing() -> f32 {
    0.25
}

/// Decoded custom brush tip: normalized alpha values (0.0 = transparent, 1.0 = full).
#[derive(Debug, Clone)]
struct TipImage {
    width: usize,
    height: usize,
    alpha: Vec<f32>,
}

#[derive(Debug, Clone)]
struct RasterImage {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

fn decode_raster_image(base64_image: &str) -> Option<RasterImage> {
    use image::GenericImageView;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(base64_image)
        .ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    let (w, h) = img.dimensions();
    Some(RasterImage {
        width: w as usize,
        height: h as usize,
        rgba: img.to_rgba8().into_raw(),
    })
}

fn decode_tip_image(base64_png: &str) -> Option<TipImage> {
    use image::GenericImageView;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(base64_png)
        .ok()?;
    let img = image::load_from_memory(&bytes).ok()?;
    let (w, h) = img.dimensions();
    let rgba = img.to_rgba8();
    let mut alpha = Vec::with_capacity((w * h) as usize);
    for pixel in rgba.pixels() {
        // Use luminance of RGB as the tip alpha (white = opaque, black = transparent).
        // If the image has actual alpha, multiply it in.
        let lum =
            (pixel[0] as f32 * 0.299 + pixel[1] as f32 * 0.587 + pixel[2] as f32 * 0.114) / 255.0;
        let a = pixel[3] as f32 / 255.0;
        alpha.push(lum * a);
    }
    Some(TipImage {
        width: w as usize,
        height: h as usize,
        alpha,
    })
}

/// Sample the tip image at a position within the stamp radius.
/// (lx, ly) are local coords relative to stamp center, already rotated.
/// radius is the current stamp radius.
fn sample_tip(tip: &TipImage, lx: f32, ly: f32, radius: f32) -> f32 {
    // Map local coords to tip image UV: center of tip = center of image
    let u = (lx / radius + 1.0) * 0.5 * (tip.width as f32 - 1.0);
    let v = (ly / radius + 1.0) * 0.5 * (tip.height as f32 - 1.0);
    if u < 0.0 || v < 0.0 || u >= tip.width as f32 || v >= tip.height as f32 {
        return 0.0;
    }
    let x0 = u.floor() as usize;
    let y0 = v.floor() as usize;
    let x1 = (x0 + 1).min(tip.width - 1);
    let y1 = (y0 + 1).min(tip.height - 1);
    let fx = u - x0 as f32;
    let fy = v - y0 as f32;
    let tl = tip.alpha[y0 * tip.width + x0];
    let tr = tip.alpha[y0 * tip.width + x1];
    let bl = tip.alpha[y1 * tip.width + x0];
    let br = tip.alpha[y1 * tip.width + x1];
    tl * (1.0 - fx) * (1.0 - fy) + tr * fx * (1.0 - fy) + bl * (1.0 - fx) * fy + br * fx * fy
}

#[derive(Debug, Clone, Copy)]
struct StrokeSampler {
    spacing_ratio: f32,
    angle_follow: bool,
    angle_offset: f32,
    position_jitter: f32,
}

#[derive(Debug, Clone)]
struct DabShape {
    hardness: f32,
    angle_rad: f32,
    aspect: f32,
    texture_mask: Option<TextureMask>,
    tip: Option<TipImage>,
}

#[derive(Debug, Clone, Copy)]
struct PigmentModel {
    base_color: [u8; 3],
    end_color: Option<[u8; 3]>,
    base_size: f32,
    end_size: Option<f32>,
    opacity: f32,
    flow: f32,
    size_jitter: f32,
    opacity_jitter: f32,
    wetness: f32,
    blend_mode: BlendMode,
}

#[derive(Debug, Clone)]
struct SurfaceModel {
    grain: Option<Vec<f32>>,
}

#[derive(Debug, Clone)]
struct BrushRenderPlan {
    sampler: StrokeSampler,
    dab: DabShape,
    pigment: PigmentModel,
    surface: SurfaceModel,
}

impl BrushRenderPlan {
    fn from_brush(brush: &Brush, grain: Option<&[f32]>) -> anyhow::Result<Self> {
        let base_color = parse_hex_rgb(&brush.color)?;
        let end_color = match &brush.color_end {
            Some(hex) => Some(parse_hex_rgb(hex)?),
            None => None,
        };
        let angle_rad = brush.angle.to_radians();
        let aspect = if matches!(brush.r#type, BrushType::Flat) {
            0.3
        } else {
            1.0
        };
        Ok(Self {
            sampler: StrokeSampler {
                spacing_ratio: brush.spacing.clamp(0.01, 2.0),
                angle_follow: brush.angle_follow_stroke,
                angle_offset: angle_rad,
                position_jitter: brush.position_jitter.clamp(0.0, 1.0),
            },
            dab: DabShape {
                hardness: brush.hardness.clamp(0.0, 1.0),
                angle_rad,
                aspect,
                texture_mask: generate_texture_mask(&brush.texture),
                tip: brush.tip_image.as_deref().and_then(decode_tip_image),
            },
            pigment: PigmentModel {
                base_color,
                end_color,
                base_size: brush.size,
                end_size: brush.size_end,
                opacity: brush.opacity.clamp(0.0, 1.0),
                flow: brush.flow.clamp(0.0, 1.0),
                size_jitter: brush.size_jitter.clamp(0.0, 1.0),
                opacity_jitter: brush.opacity_jitter.clamp(0.0, 1.0),
                wetness: brush.wetness.clamp(0.0, 1.0),
                blend_mode: brush.blend_mode,
            },
            surface: SurfaceModel {
                grain: grain.map(|g| g.to_vec()),
            },
        })
    }
}

// ---------------------------------------------------------------------------
// Public types — Point (compact array format)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct Point {
    pub x: f32,
    pub y: f32,
    pub pressure: f32,
    /// Per-point opacity override (0.0-1.0). None = use brush opacity.
    pub opacity: Option<f32>,
}

impl Point {
    pub fn new(x: f32, y: f32, pressure: f32) -> Self {
        Self {
            x,
            y,
            pressure,
            opacity: None,
        }
    }
    pub fn with_opacity(x: f32, y: f32, pressure: f32, opacity: f32) -> Self {
        Self {
            x,
            y,
            pressure,
            opacity: Some(opacity),
        }
    }
}

impl Serialize for Point {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.opacity {
            Some(op) => (self.x, self.y, self.pressure, op).serialize(serializer),
            None => {
                if (self.pressure - 1.0).abs() < f32::EPSILON {
                    (self.x, self.y).serialize(serializer)
                } else {
                    (self.x, self.y, self.pressure).serialize(serializer)
                }
            }
        }
    }
}

impl<'de> Deserialize<'de> for Point {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let arr: Vec<f32> = Vec::deserialize(deserializer)?;
        match arr.len() {
            2 => Ok(Point {
                x: arr[0],
                y: arr[1],
                pressure: 1.0,
                opacity: None,
            }),
            3 => Ok(Point {
                x: arr[0],
                y: arr[1],
                pressure: arr[2],
                opacity: None,
            }),
            4 => Ok(Point {
                x: arr[0],
                y: arr[1],
                pressure: arr[2],
                opacity: Some(arr[3]),
            }),
            _ => Err(serde::de::Error::custom(
                "point must be [x,y] or [x,y,pressure] or [x,y,pressure,opacity]",
            )),
        }
    }
}

// ---------------------------------------------------------------------------
// Public types — Export format
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Png,
    Jpeg,
    Webp,
}

// ---------------------------------------------------------------------------
// Public types — Path segments
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PathSegment {
    MoveTo {
        x: f32,
        y: f32,
    },
    LineTo {
        x: f32,
        y: f32,
    },
    QuadTo {
        cx: f32,
        cy: f32,
        x: f32,
        y: f32,
    },
    CubicTo {
        cx1: f32,
        cy1: f32,
        cx2: f32,
        cy2: f32,
        x: f32,
        y: f32,
    },
    Close,
}

fn single_lift() -> u8 {
    1
}

// ---------------------------------------------------------------------------
// Public types — Draw commands
// ---------------------------------------------------------------------------

/// Feathering on the left and right of the directed pencil path.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum GraphiteFeather {
    Uniform(f32),
    Sides([f32; 2]),
}

impl Default for GraphiteFeather {
    fn default() -> Self {
        Self::Uniform(0.)
    }
}

impl GraphiteFeather {
    pub fn sides(self) -> [f32; 2] {
        match self {
            Self::Uniform(value) => [value; 2],
            Self::Sides(values) => values,
        }
    }

    pub fn is_valid(self) -> bool {
        self.sides().into_iter().all(|v| (0.0..=1.).contains(&v))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphiteTexture {
    #[default]
    Standard,
    Sketch,
    Textured,
    /// Coarse fibres with pressure-dependent settling of soft graphite.
    Layered,
}

impl GraphiteTexture {
    fn standard(&self) -> bool {
        *self == Self::Standard
    }

    // Older projects store a boolean "sketch". Keep a single texture choice
    // as new surfaces are introduced, independent of mechanical tooth.
    fn read<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Input {
            Legacy(bool),
            Named(GraphiteTexture),
        }
        Ok(match Input::deserialize(d)? {
            Input::Legacy(true) => Self::Sketch,
            Input::Legacy(false) => Self::Standard,
            Input::Named(texture) => texture,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DrawCommand {
    LayerCreate {
        name: String,
        #[serde(default = "default_one")]
        opacity: f32,
    },
    LayerSelect {
        layer: String,
    },
    LayerSetOpacity {
        layer: String,
        opacity: f32,
    },
    LayerSetVisible {
        layer: String,
        visible: bool,
    },
    Stroke {
        points: Vec<Point>,
        brush: Brush,
    },
    /// Preserve dab spacing across sampled curve segments. Legacy strokes
    /// restart the sampler at each point and retain their original appearance.
    CurveStroke {
        points: Vec<Point>,
        brush: Brush,
    },
    /// One guide with a reproducible row of tapered hairs.
    Fur {
        points: Vec<Point>,
        length: f32,
        color: String,
        opacity: f32,
        strands: u16,
        right: bool,
        seed: u32,
    },
    /// Lift loose graphite towards the original paper or painted underlay.
    GraphiteLift {
        points: Vec<Point>,
        radius: f32,
        opacity: f32,
        #[serde(default = "single_lift")]
        passes: u8,
    },
    /// Move existing loose graphite on the active layer without adding lead.
    GraphiteSmudge {
        points: Vec<Point>,
        radius: f32,
        opacity: f32,
    },
    /// Dry graphite with pressure-sensitive transfer and a page-fixed tooth.
    Graphite {
        points: Vec<Point>,
        radius: f32,
        color: String,
        opacity: f32,
        softness: f32,
        grain: f32,
        side: bool,
        /// Projects created before the joint and pressure revision omit this.
        #[serde(default)]
        refined: bool,
        /// Repeated visits within the same stroke can deposit more graphite.
        #[serde(default)]
        buildup: bool,
        /// Optional paper relief for interactions between successive marks.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tooth: Option<f32>,
        /// Broad, short contact patch with paper-dependent transfer.
        #[serde(default)]
        flat: bool,
        /// Hard lead leaves a textured impression for subsequent soft marks.
        #[serde(default)]
        imprint: bool,
        /// A pointed tip with reduced coarse paper contrast on narrow contacts.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        fine: bool,
        /// Fraction of the graphite radius that fades into the paper.
        #[serde(default)]
        feather: GraphiteFeather,
        #[serde(default, alias = "sketch", deserialize_with = "GraphiteTexture::read",
                skip_serializing_if = "GraphiteTexture::standard")]
        texture: GraphiteTexture,
    },
    /// A translucent wash with paper-anchored granulation and a pooled rim.
    Watercolor {
        points: Vec<Point>,
        radius: f32,
        color: String,
        opacity: f32,
        water: f32,
        grain: f32,
    },
    Fill {
        color: String,
        #[serde(default = "default_one")]
        opacity: f32,
    },
    Erase {
        points: Vec<Point>,
        size: f32,
        #[serde(default = "default_hardness")]
        hardness: f32,
    },
    /// Scatter random brush dabs within an elliptical region.
    Scatter {
        /// Center X
        cx: f32,
        /// Center Y
        cy: f32,
        /// Horizontal radius of scatter region
        rx: f32,
        /// Vertical radius of scatter region
        ry: f32,
        /// Number of dabs to place
        count: u32,
        brush: Brush,
        /// Random seed (optional, for reproducibility)
        #[serde(default)]
        seed: u32,
    },
    /// Fill a closed polygon defined by vertex points.
    FillPath {
        /// Polygon vertices (minimum 3)
        vertices: Vec<Point>,
        color: String,
        #[serde(default = "default_one")]
        opacity: f32,
    },
    /// Flat color with fractional coverage along the outline.
    SmoothFill {
        vertices: Vec<Point>,
        color: String,
        #[serde(default = "default_one")]
        opacity: f32,
    },
    /// Rounded relief inferred from a closed silhouette. Light points toward the source in page space.
    LitFill {
        vertices: Vec<Point>,
        color: String,
        opacity: f32,
        light: [f32; 2],
        shadow: bool,
        gloss: f32,
    },
    /// Stroke along a richer path (move_to / line_to / quad_to / cubic_to / close).
    PathStroke {
        segments: Vec<PathSegment>,
        brush: Brush,
    },
    /// Fill and/or stroke a richer closed path shape.
    PathShape {
        segments: Vec<PathSegment>,
        #[serde(default)]
        fill: Option<String>,
        #[serde(default)]
        stroke: Option<String>,
        #[serde(default = "default_stroke_width")]
        stroke_width: f32,
        #[serde(default = "default_one")]
        opacity: f32,
    },
    /// Simulate ink/paint diffusion on the active layer.
    /// Each step spreads colored pixels outward, creating a bleed/bloom effect.
    Diffuse {
        /// Number of diffusion iterations (1-50)
        steps: u32,
        /// Diffusion strength per step 0.0-1.0 (how much color spreads)
        #[serde(default = "default_diffuse_strength")]
        strength: f32,
    },
    /// Set the paper grain texture for the canvas. Affects all subsequent strokes.
    SetPaperGrain {
        grain: PaperGrainType,
        /// Grain intensity 0.0-1.0 (0 = no effect, 1 = maximum texture)
        #[serde(default = "default_grain_intensity")]
        intensity: f32,
    },
    /// Place an embedded raster image (base64 PNG/JPEG/WebP) onto the active layer.
    Image {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        /// Base64-encoded image data (PNG, JPEG, or WebP)
        data: String,
        #[serde(default = "default_one")]
        opacity: f32,
    },
    /// Destructively clip the active layer to a (optionally rounded) rectangle.
    ClipRect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        #[serde(default)]
        radius: f32,
    },
    /// Destructively clip the active layer to an ellipse.
    ClipEllipse {
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
    },
    /// Destructively clip the active layer to a polygon.
    ClipPath {
        vertices: Vec<Point>,
    },
    /// Multiply the active layer's alpha by an embedded image's alpha channel.
    MaskImage {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        data: String,
        #[serde(default)]
        invert: bool,
    },
    /// Multiply the active layer's alpha by another layer's alpha channel.
    MaskLayer {
        layer: String,
        #[serde(default)]
        invert: bool,
    },
    /// Render text onto the active layer.
    Text {
        /// X position (left edge when align="left", center when align="center", right edge when align="right")
        x: f32,
        /// Baseline Y position
        y: f32,
        /// The text string to render
        text: String,
        /// Font size in pixels
        font_size: f32,
        /// Text color "#RRGGBB"
        color: String,
        /// Font weight: "regular" or "bold" (default: "regular")
        #[serde(default = "default_font_weight")]
        font_weight: String,
        /// Horizontal alignment: "left", "center", or "right" (default: "left").
        /// When "center", x is treated as the center point of the text.
        /// When "right", x is treated as the right edge.
        #[serde(default = "default_text_align")]
        align: String,
        /// Opacity 0.0-1.0 (default: 1.0)
        #[serde(default = "default_one")]
        opacity: f32,
    },
    /// Text box with wrapping and alignment.
    TextBox {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        text: String,
        font_size: f32,
        color: String,
        #[serde(default = "default_font_weight")]
        font_weight: String,
        #[serde(default = "default_text_align")]
        align: String,
        #[serde(default)]
        line_height: Option<f32>,
        #[serde(default = "default_one")]
        opacity: f32,
    },
    /// Rectangle (optionally rounded corners).
    Rect {
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        /// Corner radius for rounded rectangles (default: 0 = sharp corners)
        #[serde(default)]
        radius: f32,
        /// Fill color "#RRGGBB". Omit or null = no fill.
        #[serde(default)]
        fill: Option<String>,
        /// Border color "#RRGGBB". Omit or null = no border.
        #[serde(default)]
        stroke: Option<String>,
        /// Border width in pixels (default: 1)
        #[serde(default = "default_stroke_width")]
        stroke_width: f32,
        #[serde(default = "default_one")]
        opacity: f32,
    },
    /// Ellipse or circle (rx == ry).
    Ellipse {
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        #[serde(default)]
        fill: Option<String>,
        #[serde(default)]
        stroke: Option<String>,
        #[serde(default = "default_stroke_width")]
        stroke_width: f32,
        #[serde(default = "default_one")]
        opacity: f32,
    },
    /// Straight line segment.
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        /// Line width in pixels
        #[serde(default = "default_stroke_width")]
        width: f32,
        color: String,
        #[serde(default = "default_one")]
        opacity: f32,
    },
    /// Line with an arrowhead at the end point.
    Arrow {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        #[serde(default = "default_stroke_width")]
        width: f32,
        color: String,
        /// Arrowhead size. Default = width * 3.
        #[serde(default)]
        head_size: Option<f32>,
        #[serde(default = "default_one")]
        opacity: f32,
    },
    /// Regular polygon primitive.
    Polygon {
        cx: f32,
        cy: f32,
        r: f32,
        sides: u32,
        #[serde(default)]
        rotation: f32,
        #[serde(default)]
        fill: Option<String>,
        #[serde(default)]
        stroke: Option<String>,
        #[serde(default = "default_stroke_width")]
        stroke_width: f32,
        #[serde(default = "default_one")]
        opacity: f32,
    },
    /// Cubic or quadratic bezier stroke. Supports 3 control points (quadratic) or 4 (cubic).
    Bezier {
        points: Vec<Point>,
        brush: Brush,
    },
    /// Linear or radial gradient fill on the active layer.
    Gradient {
        /// "linear" or "radial"
        gradient_type: String,
        /// Start X (linear) or center X (radial)
        x1: f32,
        /// Start Y (linear) or center Y (radial)
        y1: f32,
        /// End X (linear) or ignored for radial
        #[serde(default)]
        x2: f32,
        /// End Y (linear) or ignored for radial
        #[serde(default)]
        y2: f32,
        /// Radius for radial gradient
        #[serde(default)]
        radius: f32,
        /// Start color "#RRGGBB"
        color_start: String,
        /// End color "#RRGGBB"
        color_end: String,
        #[serde(default = "default_one")]
        opacity: f32,
    },
    /// Apply a drop shadow to all visible content on the active layer.
    Shadow {
        /// Horizontal offset (positive = right)
        #[serde(default)]
        offset_x: f32,
        /// Vertical offset (positive = down)
        #[serde(default)]
        offset_y: f32,
        /// Blur radius (0 = sharp shadow)
        #[serde(default = "default_shadow_blur")]
        blur_radius: f32,
        /// Shadow color "#RRGGBB"
        #[serde(default = "default_shadow_color")]
        color: String,
        /// Shadow opacity 0.0-1.0
        #[serde(default = "default_shadow_opacity")]
        opacity: f32,
    },
    /// Apply Gaussian blur to the active layer.
    Blur {
        /// Blur radius in pixels (larger = more blur)
        radius: f32,
    },
    ClearLayer,

    // -- Transform commands ---------------------------------------------------
    /// Translate (move) the active layer by dx/dy pixels.
    Translate {
        dx: f32,
        dy: f32,
    },
    /// Rotate the active layer around (cx, cy) by the given angle in degrees.
    /// Positive = clockwise.  Uses bilinear interpolation.
    Rotate {
        /// Center X of rotation (default: canvas center)
        #[serde(default)]
        cx: Option<f32>,
        /// Center Y of rotation (default: canvas center)
        #[serde(default)]
        cy: Option<f32>,
        /// Rotation angle in degrees (positive = clockwise)
        angle: f32,
    },
    /// Scale the active layer around (cx, cy) by the given factor(s).
    /// Uses bilinear interpolation.
    Scale {
        /// Center X of scaling (default: canvas center)
        #[serde(default)]
        cx: Option<f32>,
        /// Center Y of scaling (default: canvas center)
        #[serde(default)]
        cy: Option<f32>,
        /// Horizontal scale factor (1.0 = no change)
        sx: f32,
        /// Vertical scale factor (default: same as sx for uniform scaling)
        #[serde(default)]
        sy: Option<f32>,
    },
    /// Flip the active layer horizontally or vertically.
    Flip {
        /// "horizontal" or "vertical"
        direction: String,
    },
    /// Smudge existing pixels along a path.
    Smudge {
        points: Vec<Point>,
        size: f32,
        #[serde(default = "default_smudge_strength")]
        strength: f32,
    },
}

fn default_stroke_width() -> f32 {
    1.0
}
fn default_shadow_blur() -> f32 {
    4.0
}
fn default_shadow_color() -> String {
    "#000000".to_string()
}
fn default_shadow_opacity() -> f32 {
    0.3
}
fn default_diffuse_strength() -> f32 {
    0.5
}
fn default_grain_intensity() -> f32 {
    0.5
}
fn default_font_weight() -> String {
    "regular".to_string()
}
fn default_text_align() -> String {
    "left".to_string()
}
fn default_smudge_strength() -> f32 {
    0.5
}

// ---------------------------------------------------------------------------
// Layer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Layer {
    pub name: String,
    pub opacity: f32,
    pub visible: bool,
    pub pixels: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LayerInfo {
    pub name: String,
    pub opacity: f32,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LayerInspect {
    pub name: String,
    pub opacity: f32,
    pub visible: bool,
    pub non_empty_pixels: usize,
    pub bounds: Option<[u32; 4]>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CanvasInspect {
    pub id: String,
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    pub revision: u64,
    pub active_layer: String,
    pub command_count: usize,
    pub layers: Vec<LayerInspect>,
}

// ---------------------------------------------------------------------------
// Font system (embedded Inter font + CJK fallback)
// ---------------------------------------------------------------------------

static FONT_REGULAR: &[u8] = include_bytes!("../fonts/Inter-Regular.ttf");
static FONT_BOLD: &[u8] = include_bytes!("../fonts/Inter-Bold.ttf");
static FONT_CJK_REGULAR: &[u8] = include_bytes!("../fonts/NotoSansSC-Regular.ttf");

use std::sync::OnceLock;

struct EmbeddedFonts {
    regular: fontdue::Font,
    bold: fontdue::Font,
    cjk_regular: fontdue::Font,
}

fn embedded_fonts() -> &'static EmbeddedFonts {
    static FONTS: OnceLock<EmbeddedFonts> = OnceLock::new();
    FONTS.get_or_init(|| {
        let settings = fontdue::FontSettings::default();
        EmbeddedFonts {
            regular: fontdue::Font::from_bytes(FONT_REGULAR, settings).expect("bad Inter-Regular"),
            bold: fontdue::Font::from_bytes(FONT_BOLD, settings).expect("bad Inter-Bold"),
            cjk_regular: fontdue::Font::from_bytes(FONT_CJK_REGULAR, settings)
                .expect("bad NotoSansSC-Regular"),
        }
    })
}

// ---------------------------------------------------------------------------
// Canvas
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct CanvasSnapshot {
    revision: u64,
    change: HistoryChange,
}

/// A graphite append leaves scene metadata untouched. Only its tail has to
/// move between the document and redo. Edits of existing marks keep a scene.
#[derive(Debug, Clone)]
enum HistoryChange {
    Replace(SceneState),
    Truncate(usize),
    Extend(Vec<DrawCommand>),
}

impl CanvasSnapshot {
    fn swap(self, scene: &mut SceneState, revision: &mut u64) -> Self {
        use HistoryChange::*;
        let change = match self.change {
            Replace(saved) => Replace(std::mem::replace(scene, saved)),
            Truncate(len) => Extend(scene.commands.split_off(len)),
            Extend(tail) => {
                let len = scene.commands.len();
                scene.commands.extend(tail);
                Truncate(len)
            }
        };
        Self { revision: std::mem::replace(revision, self.revision), change }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SurfaceState {
    paper_grain_type: PaperGrainType,
    paper_grain_intensity: f32,
}

impl Default for SurfaceState {
    fn default() -> Self {
        Self {
            paper_grain_type: PaperGrainType::None,
            paper_grain_intensity: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SceneState {
    #[serde(default)]
    object_ids: std::collections::BTreeMap<usize, String>,
    background_rgba: [u8; 4],
    active_layer: String,
    commands: Vec<DrawCommand>,
    #[serde(default)]
    surface: SurfaceState,
}

impl SceneState {
    fn new(background_rgba: [u8; 4]) -> Self {
        Self {
            object_ids: Default::default(),
            background_rgba,
            active_layer: "base".to_string(),
            commands: Vec::new(),
            surface: SurfaceState::default(),
        }
    }
}

#[derive(Debug)]
pub struct Canvas {
    pub id: String,
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    pub revision: u64,
    pub active_layer: String,
    pub layers: Vec<Layer>,
    undo_stack: Vec<CanvasSnapshot>,
    redo_stack: Vec<CanvasSnapshot>,
    // Derived from strokes, like the pixel buffers. Never store in undo snapshots.
    graphite_beds: HashMap<String, graphite::Bed>,
    paper_grain: Option<Vec<f32>>,
    paper_grain_intensity: f32,
    background_rgba: [u8; 4],
    /// Scene/document truth. Raster layers are derived from this.
    scene: SceneState,
}

#[derive(Debug, Serialize)]
pub struct CanvasInfo {
    pub id: String,
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    pub revision: u64,
    pub active_layer: String,
    pub layers: Vec<LayerInfo>,
}

impl Canvas {
    pub fn new(
        width: u32,
        height: u32,
        dpi: u32,
        background: Option<&str>,
    ) -> anyhow::Result<Self> {
        let bg_color = match background {
            Some("transparent") | None => [0u8, 0, 0, 0],
            Some(hex) => {
                let rgb = parse_hex_rgb(hex)?;
                [rgb[0], rgb[1], rgb[2], 255]
            }
        };

        let pixel_count = (width * height) as usize;
        let mut pixels = vec![0u8; pixel_count * 4];
        for i in 0..pixel_count {
            let idx = i * 4;
            pixels[idx] = bg_color[0];
            pixels[idx + 1] = bg_color[1];
            pixels[idx + 2] = bg_color[2];
            pixels[idx + 3] = bg_color[3];
        }

        let base = Layer {
            name: "base".to_string(),
            opacity: 1.0,
            visible: true,
            pixels,
        };
        let scene = SceneState::new(bg_color);

        Ok(Self {
            id: Uuid::new_v4().to_string(),
            width,
            height,
            dpi,
            revision: 1,
            active_layer: "base".to_string(),
            layers: vec![base],
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            graphite_beds: HashMap::new(),
            paper_grain: None,
            paper_grain_intensity: 0.0,
            background_rgba: bg_color,
            scene,
        })
    }

    pub fn info(&self) -> CanvasInfo {
        CanvasInfo {
            id: self.id.clone(),
            width: self.width,
            height: self.height,
            dpi: self.dpi,
            revision: self.revision,
            active_layer: self.active_layer.clone(),
            layers: self
                .layers
                .iter()
                .map(|l| LayerInfo {
                    name: l.name.clone(),
                    opacity: l.opacity,
                    visible: l.visible,
                })
                .collect(),
        }
    }

    pub fn inspect(&self) -> CanvasInspect {
        CanvasInspect {
            id: self.id.clone(),
            width: self.width,
            height: self.height,
            dpi: self.dpi,
            revision: self.revision,
            active_layer: self.active_layer.clone(),
            command_count: self.scene.commands.len(),
            layers: self
                .layers
                .iter()
                .map(|l| LayerInspect {
                    name: l.name.clone(),
                    opacity: l.opacity,
                    visible: l.visible,
                    non_empty_pixels: count_non_empty_pixels(&l.pixels),
                    bounds: compute_non_empty_bounds(&l.pixels, self.width, self.height),
                })
                .collect(),
        }
    }

    pub fn apply_commands(&mut self, commands: &[DrawCommand]) -> anyhow::Result<()> {
        for cmd in commands {
            self.apply_one(cmd)?;
        }
        Ok(())
    }

    /// Commit generated primitives together, retaining one undo point for the whole scene.
    pub fn apply_group(&mut self, commands: &[DrawCommand]) -> anyhow::Result<()> {
        if commands.is_empty() {
            return Ok(());
        }
        self.apply_tagged_group(commands, &[])
    }

    pub fn apply_tagged_group(&mut self, commands: &[DrawCommand], tags: &[(usize, &str)]) -> anyhow::Result<()> {
        for &(i, id) in tags {
            anyhow::ensure!(i < commands.len() && !id.trim().is_empty() && id.len() <= 128, "invalid object tag");
        }
        // Tagged groups need a scene snapshot, including for graphite.
        if tags.is_empty() && commands.iter().all(graphite::handles) {
            self.execute_graphite(commands, true)?;
            self.scene.commands.extend_from_slice(commands);
            return Ok(());
        }
        // Isolate edits without serializing the project or repainting every
        // previous group. History is moved only after all commands succeed.
        let mut staged = Self {
            id: self.id.clone(),
            width: self.width,
            height: self.height,
            dpi: self.dpi,
            revision: self.revision,
            active_layer: self.active_layer.clone(),
            layers: self.layers.clone(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            graphite_beds: self.graphite_beds.clone(),
            paper_grain: self.paper_grain.clone(),
            paper_grain_intensity: self.paper_grain_intensity,
            background_rgba: self.background_rgba,
            scene: self.scene.clone(),
        };
        for command in commands {
            staged.execute_command(command, false)?;
            staged.scene.commands.push(command.clone());
        }
        for &(i, id) in tags {
            staged.scene.object_ids.insert(self.command_count() + i, id.to_owned());
        }
        staged.scene.active_layer = staged.active_layer.clone();
        staged.scene.background_rgba = staged.background_rgba;
        staged.scene.surface.paper_grain_intensity = staged.paper_grain_intensity;
        self.commit_group(staged);
        Ok(())
    }

    fn commit_group(&mut self, mut staged: Self) {
        staged.undo_stack = std::mem::take(&mut self.undo_stack);
        staged.revision = self.revision + 1;
        let previous = std::mem::replace(self, staged);
        self.record_undo(previous.revision, HistoryChange::Replace(previous.scene));
    }

    fn execute_graphite(&mut self, commands: &[DrawCommand], track_undo: bool) -> anyhow::Result<()> {
        self.paint_graphite(commands)?;
        if track_undo {
            self.record_undo(self.revision, HistoryChange::Truncate(self.scene.commands.len()));
            self.bump();
        }
        Ok(())
    }

    pub fn undo(&mut self, steps: usize) -> anyhow::Result<()> {
        self.navigate_history(steps, false)
    }

    pub fn redo(&mut self, steps: usize) -> anyhow::Result<()> {
        self.navigate_history(steps, true)
    }

    fn navigate_history(&mut self, steps: usize, redo: bool) -> anyhow::Result<()> {
        let (from, to) = if redo {
            (&mut self.redo_stack, &mut self.undo_stack)
        } else {
            (&mut self.undo_stack, &mut self.redo_stack)
        };
        if from.is_empty() {
            return Ok(());
        }
        for _ in 0..steps.max(1).min(from.len()) {
            let snap = from.pop().unwrap();
            to.push(snap.swap(&mut self.scene, &mut self.revision));
        }
        // Intermediate revisions are never displayed by a multi-step request.
        self.rebuild_raster()
    }

    pub fn render(&self) -> Vec<u8> {
        let mut out = vec![0u8; (self.width * self.height * 4) as usize];
        for layer in &self.layers {
            if !layer.visible {
                continue;
            }
            alpha_blend_layer(&mut out, &layer.pixels, layer.opacity);
        }
        out
    }

    pub fn encode(&self, format: ExportFormat, quality: Option<u8>) -> anyhow::Result<Vec<u8>> {
        self.encode_with_supersampling(format, quality, None)
    }

    pub fn encode_with_supersampling(
        &self,
        format: ExportFormat,
        quality: Option<u8>,
        supersampling: Option<u8>,
    ) -> anyhow::Result<Vec<u8>> {
        let factor = validate_supersampling_factor(supersampling)?;
        let (rgba, out_w, out_h) = self.render_for_export(factor)?;
        let mut bytes = Vec::new();
        match format {
            ExportFormat::Png => {
                PngEncoder::new(&mut bytes).write_image(
                    &rgba,
                    out_w,
                    out_h,
                    ColorType::Rgba8.into(),
                )?;
            }
            ExportFormat::Jpeg => {
                let q = quality.unwrap_or(90);
                let rgb = rgba_to_rgb(&rgba);
                let mut cursor = Cursor::new(&mut bytes);
                JpegEncoder::new_with_quality(&mut cursor, q).encode(
                    &rgb,
                    out_w,
                    out_h,
                    ColorType::Rgb8.into(),
                )?;
            }
            ExportFormat::Webp => {
                WebPEncoder::new_lossless(&mut bytes).write_image(
                    &rgba,
                    out_w,
                    out_h,
                    ColorType::Rgba8.into(),
                )?;
            }
        }
        Ok(bytes)
    }

    fn render_for_export(&self, supersampling_factor: u32) -> anyhow::Result<(Vec<u8>, u32, u32)> {
        if supersampling_factor == 1 {
            return Ok((self.render(), self.width, self.height));
        }

        // Re-render from command history at higher resolution, then downsample.
        let hi_w = self
            .width
            .checked_mul(supersampling_factor)
            .ok_or_else(|| anyhow::anyhow!("supersampled width overflow"))?;
        let hi_h = self
            .height
            .checked_mul(supersampling_factor)
            .ok_or_else(|| anyhow::anyhow!("supersampled height overflow"))?;
        // At 8192² and 4x, even one RGBA buffer exceeds u32 indexing.
        // Bound temporary layers to 1 GiB each before allocating any of them.
        anyhow::ensure!(
            u64::from(hi_w) * u64::from(hi_h) <= 268_435_456,
            "supersampling would exceed 268435456 pixels per layer. Reduce supersampling to 2 or 1"
        );
        let mut hi = Canvas::new(
            hi_w,
            hi_h,
            self.dpi.saturating_mul(supersampling_factor),
            Some("transparent"),
        )?;
        hi.set_base_background(self.scene.background_rgba);

        // Export replay has no edits to undo. Do not retain scaled histories.
        for cmd in &self.scene.commands {
            hi.execute_command(&scale_draw_command(cmd, supersampling_factor as f32), false)?;
        }

        hi.graphite_beds.clear();
        let hi_rgba = hi.render();
        drop(hi);
        let down = downsample_rgba_box(
            &hi_rgba,
            hi_w as usize,
            hi_h as usize,
            supersampling_factor as usize,
        );
        Ok((down, self.width, self.height))
    }

    /// Get the full command history (for replay or inspection).
    pub fn command_history(&self) -> &[DrawCommand] {
        &self.scene.commands
    }

    /// Serialize the canvas into the `.storyseed` binary payload used by save/load.
    ///
    /// Format: JSON header (metadata + command history) + per-layer zlib-compressed pixel data.
    pub fn to_project_bytes(&self) -> anyhow::Result<Vec<u8>> {
        use flate2::write::ZlibEncoder;
        use flate2::Compression;
        use std::io::Write;

        let layer_meta: Vec<serde_json::Value> = self
            .layers
            .iter()
            .map(|l| {
                serde_json::json!({
                    "name": l.name,
                    "opacity": l.opacity,
                    "visible": l.visible,
                    "pixel_bytes": l.pixels.len(),
                })
            })
            .collect();

        let header = serde_json::json!({
            "storyseed_version": "0.6",
            "id": self.id,
            "width": self.width,
            "height": self.height,
            "dpi": self.dpi,
            "revision": self.revision,
            "background_rgba": self.scene.background_rgba,
            "active_layer": self.scene.active_layer,
            "surface": self.scene.surface,
            "layers": layer_meta,
            "command_history": self.scene.commands,
            "object_ids": self.scene.object_ids,
        });

        let header_bytes = serde_json::to_vec(&header)?;
        let header_len = header_bytes.len() as u64;

        let mut bytes = Vec::new();
        // Magic bytes + header length + header JSON + compressed pixel data per layer
        bytes.write_all(b"ODRAW1")?;
        bytes.write_all(&header_len.to_le_bytes())?;
        bytes.write_all(&header_bytes)?;

        for layer in &self.layers {
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
            encoder.write_all(&layer.pixels)?;
            let compressed = encoder.finish()?;
            let comp_len = compressed.len() as u64;
            bytes.write_all(&comp_len.to_le_bytes())?;
            bytes.write_all(&compressed)?;
        }

        Ok(bytes)
    }

    /// Save the canvas as an `.storyseed` project file.
    ///
    /// The file is self-contained and can be loaded back with `Canvas::load_project`.
    pub fn save_project(&self, path: &str) -> anyhow::Result<()> {
        let bytes = self.to_project_bytes()?;
        std::fs::write(path, bytes)?;
        Ok(())
    }

    /// Deserialize a canvas from the `.storyseed` binary payload used by save/load.
    pub fn from_project_bytes(data: &[u8]) -> anyhow::Result<Self> {
        use flate2::read::ZlibDecoder;
        use std::io::Read;
        if data.len() < 14 || &data[0..6] != b"ODRAW1" {
            anyhow::bail!("not a valid .storyseed file");
        }

        let header_len = u64::from_le_bytes(data[6..14].try_into()?) as usize;
        if data.len() < 14 + header_len {
            anyhow::bail!("truncated .storyseed file (header)");
        }

        let header: serde_json::Value = serde_json::from_slice(&data[14..14 + header_len])?;

        let id = header["id"].as_str().unwrap_or("").to_string();
        let width = header["width"].as_u64().unwrap_or(100) as u32;
        let height = header["height"].as_u64().unwrap_or(100) as u32;
        let dpi = header["dpi"].as_u64().unwrap_or(72) as u32;
        let revision = header["revision"].as_u64().unwrap_or(1);
        let active_layer = header["active_layer"]
            .as_str()
            .unwrap_or("base")
            .to_string();
        let background_rgba = match header.get("background_rgba").and_then(|v| v.as_array()) {
            Some(arr) if arr.len() == 4 => [
                arr[0].as_u64().unwrap_or(0).clamp(0, 255) as u8,
                arr[1].as_u64().unwrap_or(0).clamp(0, 255) as u8,
                arr[2].as_u64().unwrap_or(0).clamp(0, 255) as u8,
                arr[3].as_u64().unwrap_or(0).clamp(0, 255) as u8,
            ],
            _ => [0, 0, 0, 0],
        };

        let layer_metas = header["layers"]
            .as_array()
            .ok_or_else(|| anyhow::anyhow!("missing layers in project file"))?;

        let command_history: Vec<DrawCommand> = match header.get("command_history") {
            Some(v) => serde_json::from_value(v.clone()).unwrap_or_default(),
            None => Vec::new(),
        };
        let surface: SurfaceState = match header.get("surface") {
            Some(v) => serde_json::from_value(v.clone()).unwrap_or_default(),
            None => SurfaceState::default(),
        };

        let mut offset = 14 + header_len;
        let mut layers = Vec::new();

        for meta in layer_metas {
            let name = meta["name"].as_str().unwrap_or("").to_string();
            let opacity = meta["opacity"].as_f64().unwrap_or(1.0) as f32;
            let visible = meta["visible"].as_bool().unwrap_or(true);

            if data.len() < offset + 8 {
                anyhow::bail!("truncated .storyseed file (layer data)");
            }
            let comp_len = u64::from_le_bytes(data[offset..offset + 8].try_into()?) as usize;
            offset += 8;

            if data.len() < offset + comp_len {
                anyhow::bail!("truncated .storyseed file (pixel data)");
            }

            let mut decoder = ZlibDecoder::new(&data[offset..offset + comp_len]);
            let mut pixels = Vec::new();
            decoder.read_to_end(&mut pixels)?;
            offset += comp_len;

            layers.push(Layer {
                name,
                opacity,
                visible,
                pixels,
            });
        }

        let mut canvas = Self {
            id,
            width,
            height,
            dpi,
            revision,
            active_layer: active_layer.clone(),
            layers,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            graphite_beds: HashMap::new(),
            paper_grain: None,
            paper_grain_intensity: 0.0,
            background_rgba,
            scene: SceneState {
                background_rgba,
                active_layer,
                object_ids: {
                    let ids: std::collections::BTreeMap<usize, String> = header.get("object_ids")
                        .map(|v| serde_json::from_value(v.clone())).transpose()?.unwrap_or_default();
                    anyhow::ensure!(ids.keys().all(|&i| i < command_history.len()), "invalid object index");
                    ids
                },
                commands: command_history,
                surface,
            },
        };
        canvas.rebuild_raster()?;
        canvas.revision = revision;
        Ok(canvas)
    }

    /// Load a canvas from an `.storyseed` project file.
    pub fn load_project(path: &str) -> anyhow::Result<Self> {
        let data = std::fs::read(path)?;
        Self::from_project_bytes(&data)
    }

    // -- private -------------------------------------------------------------

    fn apply_one(&mut self, cmd: &DrawCommand) -> anyhow::Result<()> {
        self.execute_command(cmd, true)?;
        self.scene.commands.push(cmd.clone());
        self.scene.active_layer = self.active_layer.clone();
        self.scene.background_rgba = self.background_rgba;
        self.scene.surface.paper_grain_intensity = self.paper_grain_intensity;
        self.redo_stack.clear();
        Ok(())
    }

    fn execute_command(&mut self, cmd: &DrawCommand, track_undo: bool) -> anyhow::Result<()> {
        match cmd {
            DrawCommand::Graphite { .. } | DrawCommand::GraphiteSmudge { .. }
            | DrawCommand::GraphiteLift { .. } => {
                return self.execute_graphite(std::slice::from_ref(cmd), track_undo);
            }
            DrawCommand::LayerCreate { .. }
            | DrawCommand::LayerSelect { .. }
            | DrawCommand::LayerSetOpacity { .. }
            | DrawCommand::LayerSetVisible { .. }
            | DrawCommand::ClearLayer => self.apply_layer_command(cmd, track_undo),
            DrawCommand::Stroke { .. }
            | DrawCommand::CurveStroke { .. }
            | DrawCommand::Fur { .. }
            | DrawCommand::Watercolor { .. }
            | DrawCommand::Fill { .. }
            | DrawCommand::Erase { .. }
            | DrawCommand::Scatter { .. }
            | DrawCommand::FillPath { .. }
            | DrawCommand::LitFill { .. }
            | DrawCommand::SmoothFill { .. }
            | DrawCommand::PathStroke { .. }
            | DrawCommand::Bezier { .. }
            | DrawCommand::Smudge { .. } => self.apply_brush_command(cmd, track_undo),
            DrawCommand::Text { .. }
            | DrawCommand::TextBox { .. }
            | DrawCommand::Rect { .. }
            | DrawCommand::Ellipse { .. }
            | DrawCommand::Line { .. }
            | DrawCommand::Arrow { .. }
            | DrawCommand::Polygon { .. }
            | DrawCommand::PathShape { .. }
            | DrawCommand::Image { .. } => self.apply_vector_command(cmd, track_undo),
            DrawCommand::Gradient { .. }
            | DrawCommand::Shadow { .. }
            | DrawCommand::Blur { .. }
            | DrawCommand::Diffuse { .. }
            | DrawCommand::SetPaperGrain { .. }
            | DrawCommand::ClipRect { .. }
            | DrawCommand::ClipEllipse { .. }
            | DrawCommand::ClipPath { .. }
            | DrawCommand::MaskImage { .. }
            | DrawCommand::MaskLayer { .. } => self.apply_effect_command(cmd, track_undo),
            DrawCommand::Translate { .. }
            | DrawCommand::Rotate { .. }
            | DrawCommand::Scale { .. }
            | DrawCommand::Flip { .. } => self.apply_transform_command(cmd, track_undo),
        }?;
        // Only consecutive paper-aware marks share graphite. Switching layers
        // preserves each sheet, but painting over it in another medium ends a run.
        if !self.graphite_beds.is_empty() && !matches!(cmd,
            DrawCommand::LayerSelect { .. } | DrawCommand::LayerCreate { .. }
            | DrawCommand::LayerSetOpacity { .. } | DrawCommand::LayerSetVisible { .. }
            | DrawCommand::SetPaperGrain { .. }
        ) {
            self.graphite_beds.remove(&self.active_layer);
        }
        Ok(())
    }

    fn apply_layer_command(&mut self, cmd: &DrawCommand, track_undo: bool) -> anyhow::Result<()> {
        match cmd {
            DrawCommand::LayerCreate { name, opacity } => {
                if track_undo {
                    self.push_undo();
                }
                if self.layers.iter().any(|l| l.name == *name) {
                    anyhow::bail!("layer already exists: {name}");
                }
                let layer = Layer {
                    name: name.clone(),
                    opacity: opacity.clamp(0.0, 1.0),
                    visible: true,
                    pixels: vec![0u8; (self.width * self.height * 4) as usize],
                };
                self.layers.push(layer);
                self.active_layer = name.clone();
                if track_undo {
                    self.bump();
                }
            }
            DrawCommand::LayerSelect { layer } => {
                if track_undo {
                    self.push_undo();
                }
                self.find_layer(layer)?;
                self.active_layer = layer.clone();
                if track_undo {
                    self.bump();
                }
            }
            DrawCommand::LayerSetOpacity { layer, opacity } => {
                if track_undo {
                    self.push_undo();
                }
                let l = self.find_layer_mut(layer)?;
                l.opacity = opacity.clamp(0.0, 1.0);
                if track_undo {
                    self.bump();
                }
            }
            DrawCommand::LayerSetVisible { layer, visible } => {
                if track_undo {
                    self.push_undo();
                }
                let l = self.find_layer_mut(layer)?;
                l.visible = *visible;
                if track_undo {
                    self.bump();
                }
            }
            DrawCommand::ClearLayer => {
                if track_undo {
                    self.push_undo();
                }
                let layer = self.find_layer_mut(&self.active_layer.clone())?;
                layer.pixels.fill(0);
                if track_undo {
                    self.bump();
                }
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    fn apply_brush_command(&mut self, cmd: &DrawCommand, track_undo: bool) -> anyhow::Result<()> {
        if track_undo {
            self.push_undo();
        }
        match cmd {
            DrawCommand::Stroke { points, brush } | DrawCommand::CurveStroke { points, brush } => {
                if points.is_empty() {
                    return Err(StorySeedError::EmptyStroke.into());
                }
                self.sample_stroke(points, brush, matches!(cmd, DrawCommand::CurveStroke { .. }))?;
            }
            DrawCommand::Fur { points, length, color, opacity, strands, right, seed } => {
                self.fur(points, *length, color, *opacity, *strands, *right, *seed)?;
            }
            DrawCommand::Watercolor { points, radius, color, opacity, water, grain } => {
                self.watercolor(points, *radius, color, *opacity, *water, *grain)?;
            }
            DrawCommand::Fill { color, opacity } => {
                self.fill_layer(color, *opacity)?;
            }
            DrawCommand::Erase {
                points,
                size,
                hardness,
            } => {
                if points.is_empty() {
                    return Err(StorySeedError::EmptyStroke.into());
                }
                self.erase_stroke(points, *size, *hardness);
            }
            DrawCommand::Scatter {
                cx,
                cy,
                rx,
                ry,
                count,
                brush,
                seed,
            } => {
                self.draw_scatter(*cx, *cy, *rx, *ry, *count, brush, *seed)?;
            }
            DrawCommand::FillPath {
                vertices,
                color,
                opacity,
            } => {
                if vertices.len() < 3 {
                    anyhow::bail!("fill_path requires at least 3 vertices");
                }
                self.fill_polygon(vertices, color, *opacity)?;
            }
            DrawCommand::SmoothFill { vertices, color, opacity } => {
                self.smooth_fill(vertices, color, *opacity)?;
            }
            DrawCommand::LitFill { vertices, color, opacity, light, shadow, gloss } => {
                self.lit_fill(vertices, color, *opacity, *light, *shadow, *gloss)?;
            }
            DrawCommand::Bezier { points, brush } => {
                self.draw_bezier_stroke(points, brush)?;
            }
            DrawCommand::Smudge {
                points,
                size,
                strength,
            } => {
                if points.is_empty() {
                    return Err(StorySeedError::EmptyStroke.into());
                }
                self.smudge_stroke(points, *size, *strength);
            }
            DrawCommand::PathStroke { segments, brush } => {
                self.draw_path_stroke(segments, brush)?;
            }
            _ => unreachable!(),
        }
        if track_undo {
            self.bump();
        }
        Ok(())
    }

    fn apply_vector_command(&mut self, cmd: &DrawCommand, track_undo: bool) -> anyhow::Result<()> {
        if track_undo {
            self.push_undo();
        }
        match cmd {
            DrawCommand::Text {
                x,
                y,
                text,
                font_size,
                color,
                font_weight,
                align,
                opacity,
            } => {
                self.draw_text(*x, *y, text, *font_size, color, font_weight, align, *opacity)?;
            }
            DrawCommand::TextBox {
                x,
                y,
                width,
                height,
                text,
                font_size,
                color,
                font_weight,
                align,
                line_height,
                opacity,
            } => {
                self.draw_text_box(
                    *x,
                    *y,
                    *width,
                    *height,
                    text,
                    *font_size,
                    color,
                    font_weight,
                    align,
                    *line_height,
                    *opacity,
                )?;
            }
            DrawCommand::Rect {
                x,
                y,
                width,
                height,
                radius,
                fill,
                stroke,
                stroke_width,
                opacity,
            } => {
                self.draw_rect(
                    *x,
                    *y,
                    *width,
                    *height,
                    *radius,
                    fill.as_deref(),
                    stroke.as_deref(),
                    *stroke_width,
                    *opacity,
                )?;
            }
            DrawCommand::Ellipse {
                cx,
                cy,
                rx,
                ry,
                fill,
                stroke,
                stroke_width,
                opacity,
            } => {
                self.draw_ellipse(
                    *cx,
                    *cy,
                    *rx,
                    *ry,
                    fill.as_deref(),
                    stroke.as_deref(),
                    *stroke_width,
                    *opacity,
                )?;
            }
            DrawCommand::Line {
                x1,
                y1,
                x2,
                y2,
                width,
                color,
                opacity,
            } => {
                self.draw_line(*x1, *y1, *x2, *y2, *width, color, *opacity)?;
            }
            DrawCommand::Arrow {
                x1,
                y1,
                x2,
                y2,
                width,
                color,
                head_size,
                opacity,
            } => {
                let hs = head_size.unwrap_or(*width * 3.0);
                self.draw_arrow(*x1, *y1, *x2, *y2, *width, color, hs, *opacity)?;
            }
            DrawCommand::Polygon {
                cx,
                cy,
                r,
                sides,
                rotation,
                fill,
                stroke,
                stroke_width,
                opacity,
            } => {
                self.draw_polygon(
                    *cx,
                    *cy,
                    *r,
                    *sides,
                    *rotation,
                    fill.as_deref(),
                    stroke.as_deref(),
                    *stroke_width,
                    *opacity,
                )?;
            }
            DrawCommand::PathShape {
                segments,
                fill,
                stroke,
                stroke_width,
                opacity,
            } => {
                self.draw_path_shape(
                    segments,
                    fill.as_deref(),
                    stroke.as_deref(),
                    *stroke_width,
                    *opacity,
                )?;
            }
            DrawCommand::Image {
                x,
                y,
                width,
                height,
                data,
                opacity,
            } => {
                self.draw_image(*x, *y, *width, *height, data, *opacity)?;
            }
            _ => unreachable!(),
        }
        if track_undo {
            self.bump();
        }
        Ok(())
    }

    fn apply_effect_command(&mut self, cmd: &DrawCommand, track_undo: bool) -> anyhow::Result<()> {
        if track_undo {
            self.push_undo();
        }
        match cmd {
            DrawCommand::Gradient {
                gradient_type,
                x1,
                y1,
                x2,
                y2,
                radius,
                color_start,
                color_end,
                opacity,
            } => {
                self.draw_gradient(
                    gradient_type,
                    *x1,
                    *y1,
                    *x2,
                    *y2,
                    *radius,
                    color_start,
                    color_end,
                    *opacity,
                )?;
            }
            DrawCommand::Shadow {
                offset_x,
                offset_y,
                blur_radius,
                color,
                opacity,
            } => {
                self.apply_shadow(*offset_x, *offset_y, *blur_radius, color, *opacity)?;
            }
            DrawCommand::Blur { radius } => {
                self.apply_blur(*radius);
            }
            DrawCommand::Diffuse { steps, strength } => {
                self.diffuse_layer(*steps, *strength);
            }
            DrawCommand::SetPaperGrain { grain, intensity } => {
                self.set_paper_grain(grain, *intensity);
                self.scene.surface.paper_grain_type = grain.clone();
                self.scene.surface.paper_grain_intensity = *intensity;
            }
            DrawCommand::ClipRect {
                x,
                y,
                width,
                height,
                radius,
            } => {
                self.clip_rect(*x, *y, *width, *height, *radius);
            }
            DrawCommand::ClipEllipse { cx, cy, rx, ry } => {
                self.clip_ellipse(*cx, *cy, *rx, *ry);
            }
            DrawCommand::ClipPath { vertices } => {
                self.clip_path(vertices);
            }
            DrawCommand::MaskImage {
                x,
                y,
                width,
                height,
                data,
                invert,
            } => {
                self.mask_with_image(*x, *y, *width, *height, data, *invert)?;
            }
            DrawCommand::MaskLayer { layer, invert } => {
                self.mask_with_layer(layer, *invert)?;
            }
            _ => unreachable!(),
        }
        if track_undo {
            self.bump();
        }
        Ok(())
    }

    fn apply_transform_command(
        &mut self,
        cmd: &DrawCommand,
        track_undo: bool,
    ) -> anyhow::Result<()> {
        if track_undo {
            self.push_undo();
        }
        match cmd {
            DrawCommand::Translate { dx, dy } => {
                self.transform_translate(*dx, *dy);
            }
            DrawCommand::Rotate { cx, cy, angle } => {
                let ccx = cx.unwrap_or(self.width as f32 / 2.0);
                let ccy = cy.unwrap_or(self.height as f32 / 2.0);
                self.transform_rotate(ccx, ccy, *angle);
            }
            DrawCommand::Scale { cx, cy, sx, sy } => {
                let ccx = cx.unwrap_or(self.width as f32 / 2.0);
                let ccy = cy.unwrap_or(self.height as f32 / 2.0);
                let sy_val = sy.unwrap_or(*sx);
                self.transform_scale(ccx, ccy, *sx, sy_val);
            }
            DrawCommand::Flip { direction } => {
                self.transform_flip(direction);
            }
            _ => unreachable!(),
        }
        if track_undo {
            self.bump();
        }
        Ok(())
    }

    fn find_layer(&self, name: &str) -> anyhow::Result<&Layer> {
        self.layers
            .iter()
            .find(|l| l.name == name)
            .ok_or_else(|| StorySeedError::LayerNotFound(name.to_string()).into())
    }

    fn find_layer_mut(&mut self, name: &str) -> anyhow::Result<&mut Layer> {
        self.layers
            .iter_mut()
            .find(|l| l.name == name)
            .ok_or_else(|| StorySeedError::LayerNotFound(name.to_string()).into())
    }

    fn active_layer_mut(&mut self) -> anyhow::Result<&mut Layer> {
        let name = self.active_layer.clone();
        self.find_layer_mut(&name)
    }

    fn set_base_background(&mut self, rgba: [u8; 4]) {
        self.background_rgba = rgba;
        if let Some(base) = self.layers.first_mut() {
            for px in base.pixels.chunks_exact_mut(4) {
                px[0] = rgba[0];
                px[1] = rgba[1];
                px[2] = rgba[2];
                px[3] = rgba[3];
            }
        }
    }

    fn push_undo(&mut self) {
        self.record_undo(self.revision, HistoryChange::Replace(self.scene.clone()));
    }

    fn record_undo(&mut self, revision: u64, change: HistoryChange) {
        self.undo_stack.push(CanvasSnapshot { revision, change });
        self.redo_stack.clear();
        if self.undo_stack.len() > 100 {
            self.undo_stack.remove(0);
        }
    }

    fn blank_layers(&self, background_rgba: [u8; 4]) -> Vec<Layer> {
        let pixel_count = (self.width * self.height) as usize;
        let mut pixels = vec![0u8; pixel_count * 4];
        for i in 0..pixel_count {
            let idx = i * 4;
            pixels[idx] = background_rgba[0];
            pixels[idx + 1] = background_rgba[1];
            pixels[idx + 2] = background_rgba[2];
            pixels[idx + 3] = background_rgba[3];
        }
        vec![Layer {
            name: "base".to_string(),
            opacity: 1.0,
            visible: true,
            pixels,
        }]
    }

    fn restore_scene(&mut self, scene: SceneState) -> anyhow::Result<()> {
        self.scene = scene;
        self.rebuild_raster()
    }

    fn rebuild_raster(&mut self) -> anyhow::Result<()> {
        self.background_rgba = self.scene.background_rgba;
        self.active_layer = "base".to_string();
        self.layers = self.blank_layers(self.background_rgba);
        self.graphite_beds.clear();
        self.paper_grain = None;
        self.paper_grain_intensity = 0.0;
        let surface = self.scene.surface.clone();
        self.set_paper_grain(&surface.paper_grain_type, surface.paper_grain_intensity);
        let commands = std::mem::take(&mut self.scene.commands);
        let result = commands.iter().try_for_each(|cmd| self.execute_command(cmd, false));
        self.scene.commands = commands;
        self.active_layer = self.scene.active_layer.clone();
        result
    }

    fn bump(&mut self) {
        self.revision += 1;
    }

    // -- transform ops --------------------------------------------------------

    fn transform_translate(&mut self, dx: f32, dy: f32) {
        let w = self.width as usize;
        let h = self.height as usize;
        let name = self.active_layer.clone();
        let layer = self.layers.iter_mut().find(|l| l.name == name).unwrap();
        let src = layer.pixels.clone();
        layer.pixels.fill(0);

        for dst_y in 0..h {
            for dst_x in 0..w {
                let src_xf = dst_x as f32 - dx;
                let src_yf = dst_y as f32 - dy;
                let px = bilinear_sample(&src, w, h, src_xf, src_yf);
                let idx = (dst_y * w + dst_x) * 4;
                layer.pixels[idx..idx + 4].copy_from_slice(&px);
            }
        }
    }

    fn transform_rotate(&mut self, cx: f32, cy: f32, angle_deg: f32) {
        let w = self.width as usize;
        let h = self.height as usize;
        let name = self.active_layer.clone();
        let layer = self.layers.iter_mut().find(|l| l.name == name).unwrap();
        let src = layer.pixels.clone();
        layer.pixels.fill(0);

        let rad = -angle_deg.to_radians(); // negative for inverse mapping
        let cos_a = rad.cos();
        let sin_a = rad.sin();

        for dst_y in 0..h {
            for dst_x in 0..w {
                let rx = dst_x as f32 - cx;
                let ry = dst_y as f32 - cy;
                let src_xf = rx * cos_a - ry * sin_a + cx;
                let src_yf = rx * sin_a + ry * cos_a + cy;
                let px = bilinear_sample(&src, w, h, src_xf, src_yf);
                let idx = (dst_y * w + dst_x) * 4;
                layer.pixels[idx..idx + 4].copy_from_slice(&px);
            }
        }
    }

    fn transform_scale(&mut self, cx: f32, cy: f32, sx: f32, sy: f32) {
        let w = self.width as usize;
        let h = self.height as usize;
        let name = self.active_layer.clone();
        let layer = self.layers.iter_mut().find(|l| l.name == name).unwrap();
        let src = layer.pixels.clone();
        layer.pixels.fill(0);

        let inv_sx = if sx.abs() > 1e-6 { 1.0 / sx } else { return };
        let inv_sy = if sy.abs() > 1e-6 { 1.0 / sy } else { return };

        for dst_y in 0..h {
            for dst_x in 0..w {
                let src_xf = (dst_x as f32 - cx) * inv_sx + cx;
                let src_yf = (dst_y as f32 - cy) * inv_sy + cy;
                let px = bilinear_sample(&src, w, h, src_xf, src_yf);
                let idx = (dst_y * w + dst_x) * 4;
                layer.pixels[idx..idx + 4].copy_from_slice(&px);
            }
        }
    }

    fn transform_flip(&mut self, direction: &str) {
        let w = self.width as usize;
        let h = self.height as usize;
        let name = self.active_layer.clone();
        let layer = self.layers.iter_mut().find(|l| l.name == name).unwrap();

        match direction {
            "horizontal" => {
                for y in 0..h {
                    for x in 0..w / 2 {
                        let left = (y * w + x) * 4;
                        let right = (y * w + (w - 1 - x)) * 4;
                        for c in 0..4 {
                            layer.pixels.swap(left + c, right + c);
                        }
                    }
                }
            }
            "vertical" => {
                for y in 0..h / 2 {
                    for x in 0..w {
                        let top = (y * w + x) * 4;
                        let bot = ((h - 1 - y) * w + x) * 4;
                        for c in 0..4 {
                            layer.pixels.swap(top + c, bot + c);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    // -- drawing ops ---------------------------------------------------------

    fn draw_stroke(&mut self, points: &[Point], brush: &Brush) -> anyhow::Result<()> {
        self.sample_stroke(points, brush, false)
    }

    fn sample_stroke(&mut self, points: &[Point], brush: &Brush, continuous: bool) -> anyhow::Result<()> {
        let plan = BrushRenderPlan::from_brush(brush, self.paper_grain.as_deref())?;
        let base_color = plan.pigment.base_color;
        let end_color = plan.pigment.end_color;
        let w = self.width;
        let h = self.height;
        let pixel_count = (w * h) as usize;
        let hardness = plan.dab.hardness;
        let spacing_ratio = plan.sampler.spacing_ratio;
        let flow = plan.pigment.flow;
        let opacity = plan.pigment.opacity;
        let angle_rad = plan.dab.angle_rad;
        let size_jitter = plan.pigment.size_jitter;
        let opacity_jitter = plan.pigment.opacity_jitter;
        let base_size = plan.pigment.base_size;
        let end_size = plan.pigment.end_size;
        let wetness = plan.pigment.wetness;
        let aspect = plan.dab.aspect;

        let texture_mask = plan.dab.texture_mask;
        let grain_ref = plan.surface.grain.as_deref();
        let tip = plan.dab.tip;

        let total_length = compute_path_length(points);
        let has_gradient = end_color.is_some() || end_size.is_some();

        let angle_follow = plan.sampler.angle_follow;
        let angle_offset = plan.sampler.angle_offset;
        let pos_jitter = plan.sampler.position_jitter;

        if has_gradient {
            self.draw_stroke_gradient(
                points,
                base_color,
                end_color,
                base_size,
                end_size,
                w,
                h,
                hardness,
                spacing_ratio,
                flow,
                opacity,
                angle_rad,
                size_jitter,
                opacity_jitter,
                aspect,
                &texture_mask,
                total_length,
                plan.pigment.blend_mode,
                wetness,
                tip.as_ref(),
                angle_follow,
            )
        } else {
            let mut stroke_alpha = vec![0.0f32; pixel_count];
            let mut stamp_idx: u32 = 0;
            let mut prev = points[0];

            let do_stamp = |cx: f32,
                            cy: f32,
                            pressure: f32,
                            point_opacity: Option<f32>,
                            stamp_idx: u32,
                            stroke_alpha: &mut [f32],
                            seg_angle: f32| {
                let jitter_hash = deterministic_hash(stamp_idx);
                let size_factor = 1.0 - size_jitter * jitter_hash_channel(jitter_hash, 0);
                let opacity_factor = 1.0 - opacity_jitter * jitter_hash_channel(jitter_hash, 1);
                let radius = (base_size * pressure * size_factor).max(0.75);
                let stamp_flow = flow * opacity_factor;
                let opacity_cap = point_opacity.unwrap_or(opacity);

                let effective_angle = if angle_follow {
                    seg_angle + angle_offset
                } else {
                    angle_rad
                };

                // Position jitter: offset perpendicular to path direction
                let (jx, jy) = if pos_jitter > 0.0 {
                    let pos_hash = deterministic_hash(stamp_idx.wrapping_mul(31));
                    let offset =
                        (jitter_hash_channel(pos_hash, 2) * 2.0 - 1.0) * pos_jitter * radius;
                    let normal_angle = seg_angle + std::f32::consts::FRAC_PI_2;
                    (
                        cx + offset * normal_angle.cos(),
                        cy + offset * normal_angle.sin(),
                    )
                } else {
                    (cx, cy)
                };

                stamp_to_alpha(
                    stroke_alpha,
                    w,
                    h,
                    jx,
                    jy,
                    radius,
                    aspect,
                    effective_angle,
                    hardness,
                    stamp_flow,
                    opacity_cap,
                    &texture_mask,
                    stamp_idx,
                    grain_ref,
                    tip.as_ref(),
                );
            };

            // First stamp: use direction to next point if available
            let initial_angle = if points.len() > 1 {
                (points[1].y - points[0].y).atan2(points[1].x - points[0].x)
            } else {
                0.0
            };
            do_stamp(
                prev.x,
                prev.y,
                prev.pressure,
                prev.opacity,
                stamp_idx,
                &mut stroke_alpha,
                initial_angle,
            );
            stamp_idx += 1;

            // Carry the distance since the last dab across short curve segments.
            let mut unstamped = 0.0f32;
            for pt in points.iter().skip(1) {
                let dx = pt.x - prev.x;
                let dy = pt.y - prev.y;
                let seg_len = (dx * dx + dy * dy).sqrt();
                if seg_len < 0.01 {
                    prev = *pt;
                    continue;
                }

                let seg_angle = dy.atan2(dx);

                let mut walked = 0.0f32;
                loop {
                    let t_cur = (walked / seg_len).min(1.0);
                    let p_cur = prev.pressure + (pt.pressure - prev.pressure) * t_cur;
                    let cur_radius = (base_size * p_cur).max(1.5);
                    let step_size = (cur_radius * spacing_ratio).max(0.5);

                    let previous = walked;
                    walked += (step_size - unstamped).max(0.0);
                    if walked > seg_len {
                        if continuous {
                            unstamped += seg_len - previous;
                        }
                        break;
                    }
                    unstamped = 0.0;

                    let t = walked / seg_len;
                    let x = prev.x + dx * t;
                    let y = prev.y + dy * t;
                    let pressure = prev.pressure + (pt.pressure - prev.pressure) * t;
                    let pt_opacity = match (prev.opacity, pt.opacity) {
                        (Some(a), Some(b)) => Some(a + (b - a) * t),
                        (Some(a), None) => Some(a + (opacity - a) * t),
                        (None, Some(b)) => Some(opacity + (b - opacity) * t),
                        (None, None) => None,
                    };
                    do_stamp(
                        x,
                        y,
                        pressure,
                        pt_opacity,
                        stamp_idx,
                        &mut stroke_alpha,
                        seg_angle,
                    );
                    stamp_idx += 1;
                }
                prev = *pt;
            }

            let layer = self.active_layer_mut()?;
            let blend_mode = plan.pigment.blend_mode;
            for i in 0..pixel_count {
                let a = stroke_alpha[i];
                if a <= 0.0 {
                    continue;
                }
                let idx = i * 4;

                // Wet brush: mix brush color with existing layer color
                let final_color = if wetness > 0.0 && layer.pixels[idx + 3] > 0 {
                    let lr = layer.pixels[idx] as f32;
                    let lg = layer.pixels[idx + 1] as f32;
                    let lb = layer.pixels[idx + 2] as f32;
                    [
                        lerp(base_color[0] as f32, lr, wetness).clamp(0.0, 255.0) as u8,
                        lerp(base_color[1] as f32, lg, wetness).clamp(0.0, 255.0) as u8,
                        lerp(base_color[2] as f32, lb, wetness).clamp(0.0, 255.0) as u8,
                    ]
                } else {
                    base_color
                };

                let final_a = (a * 255.0).round().clamp(0.0, 255.0) as u8;
                let src = [final_color[0], final_color[1], final_color[2], final_a];
                alpha_blend_pixel(&mut layer.pixels, idx, src, blend_mode);
            }

            Ok(())
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_stroke_gradient(
        &mut self,
        points: &[Point],
        base_color: [u8; 3],
        end_color: Option<[u8; 3]>,
        base_size: f32,
        end_size: Option<f32>,
        w: u32,
        h: u32,
        hardness: f32,
        spacing_ratio: f32,
        flow: f32,
        opacity: f32,
        angle_rad: f32,
        size_jitter: f32,
        opacity_jitter: f32,
        aspect: f32,
        texture_mask: &Option<TextureMask>,
        total_length: f32,
        blend_mode: BlendMode,
        wetness: f32,
        tip: Option<&TipImage>,
        angle_follow: bool,
    ) -> anyhow::Result<()> {
        let pixel_count = (w * h) as usize;
        let mut stroke_alpha = vec![0.0f32; pixel_count];
        let mut stroke_r = vec![0.0f32; pixel_count];
        let mut stroke_g = vec![0.0f32; pixel_count];
        let mut stroke_b = vec![0.0f32; pixel_count];
        let grain_ref = self.paper_grain.as_deref();

        let mut stamp_idx: u32 = 0;
        let mut prev = points[0];
        let mut dist_so_far: f32 = 0.0;
        let inv_total = if total_length > 0.0 {
            1.0 / total_length
        } else {
            0.0
        };

        let angle_offset = angle_rad;
        let do_gradient_stamp = |cx: f32,
                                 cy: f32,
                                 pressure: f32,
                                 point_opacity: Option<f32>,
                                 stamp_idx: u32,
                                 path_t: f32,
                                 stroke_alpha: &mut [f32],
                                 stroke_r: &mut [f32],
                                 stroke_g: &mut [f32],
                                 stroke_b: &mut [f32],
                                 seg_angle: f32| {
            let jitter_hash = deterministic_hash(stamp_idx);
            let size_factor = 1.0 - size_jitter * jitter_hash_channel(jitter_hash, 0);
            let opacity_factor = 1.0 - opacity_jitter * jitter_hash_channel(jitter_hash, 1);
            let current_size = match end_size {
                Some(es) => lerp(base_size, es, path_t),
                None => base_size,
            };
            let radius = (current_size * pressure * size_factor).max(0.75);
            let stamp_flow = flow * opacity_factor;
            let opacity_cap = point_opacity.unwrap_or(opacity);

            let color = match end_color {
                Some(ec) => lerp_color(base_color, ec, path_t),
                None => base_color,
            };

            let effective_angle = if angle_follow {
                seg_angle + angle_offset
            } else {
                angle_rad
            };

            stamp_to_alpha_colored(
                stroke_alpha,
                stroke_r,
                stroke_g,
                stroke_b,
                w,
                h,
                cx,
                cy,
                radius,
                aspect,
                effective_angle,
                hardness,
                stamp_flow,
                opacity_cap,
                texture_mask,
                stamp_idx,
                color,
                grain_ref,
                tip,
            );
        };

        let initial_angle = if points.len() > 1 {
            (points[1].y - points[0].y).atan2(points[1].x - points[0].x)
        } else {
            0.0
        };
        do_gradient_stamp(
            prev.x,
            prev.y,
            prev.pressure,
            prev.opacity,
            stamp_idx,
            0.0,
            &mut stroke_alpha,
            &mut stroke_r,
            &mut stroke_g,
            &mut stroke_b,
            initial_angle,
        );
        stamp_idx += 1;

        for pt in points.iter().skip(1) {
            let dx = pt.x - prev.x;
            let dy = pt.y - prev.y;
            let seg_len = (dx * dx + dy * dy).sqrt();
            if seg_len < 0.01 {
                prev = *pt;
                continue;
            }

            let mut walked = 0.0f32;
            loop {
                let t_cur = (walked / seg_len).min(1.0);
                let p_cur = prev.pressure + (pt.pressure - prev.pressure) * t_cur;
                let path_t_cur = ((dist_so_far + seg_len * t_cur) * inv_total).clamp(0.0, 1.0);
                let cur_size = match end_size {
                    Some(es) => lerp(base_size, es, path_t_cur),
                    None => base_size,
                };
                let cur_radius = (cur_size * p_cur).max(1.5);
                let step_size = (cur_radius * spacing_ratio).max(0.5);

                walked += step_size;
                if walked > seg_len {
                    break;
                }

                let t = walked / seg_len;
                let x = prev.x + dx * t;
                let y = prev.y + dy * t;
                let pressure = prev.pressure + (pt.pressure - prev.pressure) * t;
                let path_t = ((dist_so_far + seg_len * t) * inv_total).clamp(0.0, 1.0);
                let pt_opacity = match (prev.opacity, pt.opacity) {
                    (Some(a), Some(b)) => Some(a + (b - a) * t),
                    (Some(a), None) => Some(a + (opacity - a) * t),
                    (None, Some(b)) => Some(opacity + (b - opacity) * t),
                    (None, None) => None,
                };
                let seg_angle = dy.atan2(dx);
                do_gradient_stamp(
                    x,
                    y,
                    pressure,
                    pt_opacity,
                    stamp_idx,
                    path_t,
                    &mut stroke_alpha,
                    &mut stroke_r,
                    &mut stroke_g,
                    &mut stroke_b,
                    seg_angle,
                );
                stamp_idx += 1;
            }
            dist_so_far += seg_len;
            prev = *pt;
        }

        let layer = self.active_layer_mut()?;
        for i in 0..pixel_count {
            let a = stroke_alpha[i];
            if a <= 0.0 {
                continue;
            }
            let inv_a = 1.0 / a;
            let mut r = (stroke_r[i] * inv_a).clamp(0.0, 255.0) as u8;
            let mut g = (stroke_g[i] * inv_a).clamp(0.0, 255.0) as u8;
            let mut b = (stroke_b[i] * inv_a).clamp(0.0, 255.0) as u8;

            let idx = i * 4;
            if wetness > 0.0 && layer.pixels[idx + 3] > 0 {
                let lr = layer.pixels[idx] as f32;
                let lg = layer.pixels[idx + 1] as f32;
                let lb = layer.pixels[idx + 2] as f32;
                r = lerp(r as f32, lr, wetness).clamp(0.0, 255.0) as u8;
                g = lerp(g as f32, lg, wetness).clamp(0.0, 255.0) as u8;
                b = lerp(b as f32, lb, wetness).clamp(0.0, 255.0) as u8;
            }

            let final_a = (a * 255.0).round().clamp(0.0, 255.0) as u8;
            let src = [r, g, b, final_a];
            alpha_blend_pixel(&mut layer.pixels, idx, src, blend_mode);
        }

        Ok(())
    }

    fn fill_layer(&mut self, color: &str, opacity: f32) -> anyhow::Result<()> {
        let rgba = parse_hex_rgba(color, opacity)?;
        let pixel_count = (self.width * self.height) as usize;
        let layer = self.active_layer_mut()?;
        for i in 0..pixel_count {
            let idx = i * 4;
            alpha_blend_pixel(&mut layer.pixels, idx, rgba, BlendMode::Normal);
        }
        Ok(())
    }

    fn erase_stroke(&mut self, points: &[Point], size: f32, hardness: f32) {
        let name = self.active_layer.clone();
        let layer = self.layers.iter_mut().find(|l| l.name == name).unwrap();
        let w = self.width;
        let h = self.height;
        let hardness = hardness.clamp(0.0, 1.0);
        let spacing_px = (size * 0.25).max(1.0);

        let mut prev = points[0];
        erase_circle(
            &mut layer.pixels,
            w,
            h,
            prev.x,
            prev.y,
            size * prev.pressure,
            hardness,
        );

        for pt in points.iter().skip(1) {
            let dx = pt.x - prev.x;
            let dy = pt.y - prev.y;
            let dist = (dx * dx + dy * dy).sqrt();
            let steps = (dist / spacing_px).ceil() as usize;

            for i in 1..=steps {
                let t = i as f32 / steps as f32;
                let x = prev.x + dx * t;
                let y = prev.y + dy * t;
                let pressure = prev.pressure + (pt.pressure - prev.pressure) * t;
                erase_circle(&mut layer.pixels, w, h, x, y, size * pressure, hardness);
            }
            prev = *pt;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_scatter(
        &mut self,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        count: u32,
        brush: &Brush,
        seed: u32,
    ) -> anyhow::Result<()> {
        let plan = BrushRenderPlan::from_brush(brush, self.paper_grain.as_deref())?;
        let base_color = plan.pigment.base_color;
        let end_color = plan.pigment.end_color;
        let w = self.width;
        let h = self.height;
        let pixel_count = (w * h) as usize;
        let hardness = plan.dab.hardness;
        let flow = plan.pigment.flow;
        let opacity = plan.pigment.opacity;
        let angle_rad = plan.dab.angle_rad;
        let size_jitter = plan.pigment.size_jitter;
        let opacity_jitter = plan.pigment.opacity_jitter;
        let aspect = plan.dab.aspect;
        let texture_mask = plan.dab.texture_mask;
        let grain_ref = plan.surface.grain.as_deref();
        let tip = plan.dab.tip;

        let has_color_grad = end_color.is_some();

        if has_color_grad {
            let mut stroke_alpha = vec![0.0f32; pixel_count];
            let mut stroke_r = vec![0.0f32; pixel_count];
            let mut stroke_g = vec![0.0f32; pixel_count];
            let mut stroke_b = vec![0.0f32; pixel_count];

            for i in 0..count {
                let h1 = deterministic_hash(seed.wrapping_add(i).wrapping_mul(2654435761));
                let h2 = deterministic_hash(h1);
                let h3 = deterministic_hash(h2);

                let r_frac = ((h1 & 0xFFFF) as f32 / 65535.0).sqrt();
                let theta = (h2 & 0xFFFF) as f32 / 65535.0 * std::f32::consts::TAU;
                let px = cx + rx * r_frac * theta.cos();
                let py = cy + ry * r_frac * theta.sin();

                let jh = deterministic_hash(h3);
                let sf = 1.0 - size_jitter * jitter_hash_channel(jh, 0);
                let of = 1.0 - opacity_jitter * jitter_hash_channel(jh, 1);
                let pressure = 0.5 + jitter_hash_channel(jh, 2) * 0.5;
                let radius = (plan.pigment.base_size * pressure * sf).max(0.75);
                let stamp_flow = flow * of;

                let dist_t = r_frac;
                let color = match end_color {
                    Some(ec) => lerp_color(base_color, ec, dist_t),
                    None => base_color,
                };

                stamp_to_alpha_colored(
                    &mut stroke_alpha,
                    &mut stroke_r,
                    &mut stroke_g,
                    &mut stroke_b,
                    w,
                    h,
                    px,
                    py,
                    radius,
                    aspect,
                    angle_rad,
                    hardness,
                    stamp_flow,
                    opacity,
                    &texture_mask,
                    i,
                    color,
                    grain_ref,
                    tip.as_ref(),
                );
            }

            let layer = self.active_layer_mut()?;
            let blend_mode = plan.pigment.blend_mode;
            for i in 0..pixel_count {
                let a = stroke_alpha[i];
                if a <= 0.0 {
                    continue;
                }
                let inv_a = 1.0 / a;
                let r = (stroke_r[i] * inv_a).clamp(0.0, 255.0) as u8;
                let g = (stroke_g[i] * inv_a).clamp(0.0, 255.0) as u8;
                let b = (stroke_b[i] * inv_a).clamp(0.0, 255.0) as u8;
                let final_a = (a * 255.0).round().clamp(0.0, 255.0) as u8;
                alpha_blend_pixel(&mut layer.pixels, i * 4, [r, g, b, final_a], blend_mode);
            }
        } else {
            let mut stroke_alpha = vec![0.0f32; pixel_count];

            for i in 0..count {
                let h1 = deterministic_hash(seed.wrapping_add(i).wrapping_mul(2654435761));
                let h2 = deterministic_hash(h1);
                let h3 = deterministic_hash(h2);

                let r_frac = ((h1 & 0xFFFF) as f32 / 65535.0).sqrt();
                let theta = (h2 & 0xFFFF) as f32 / 65535.0 * std::f32::consts::TAU;
                let px = cx + rx * r_frac * theta.cos();
                let py = cy + ry * r_frac * theta.sin();

                let jh = deterministic_hash(h3);
                let sf = 1.0 - size_jitter * jitter_hash_channel(jh, 0);
                let of = 1.0 - opacity_jitter * jitter_hash_channel(jh, 1);
                let pressure = 0.5 + jitter_hash_channel(jh, 2) * 0.5;
                let radius = (plan.pigment.base_size * pressure * sf).max(0.75);
                let stamp_flow = flow * of;

                stamp_to_alpha(
                    &mut stroke_alpha,
                    w,
                    h,
                    px,
                    py,
                    radius,
                    aspect,
                    angle_rad,
                    hardness,
                    stamp_flow,
                    opacity,
                    &texture_mask,
                    i,
                    grain_ref,
                    tip.as_ref(),
                );
            }

            let layer = self.active_layer_mut()?;
            let blend_mode = plan.pigment.blend_mode;
            for i in 0..pixel_count {
                let a = stroke_alpha[i];
                if a <= 0.0 {
                    continue;
                }
                let final_a = (a * 255.0).round().clamp(0.0, 255.0) as u8;
                let src = [base_color[0], base_color[1], base_color[2], final_a];
                alpha_blend_pixel(&mut layer.pixels, i * 4, src, blend_mode);
            }
        }

        Ok(())
    }

    fn fill_polygon(
        &mut self,
        vertices: &[Point],
        color: &str,
        opacity: f32,
    ) -> anyhow::Result<()> {
        let rgba = parse_hex_rgba(color, opacity)?;
        let w = self.width;
        let h = self.height;

        // Find bounding box
        let min_y = vertices
            .iter()
            .map(|p| p.y)
            .fold(f32::INFINITY, f32::min)
            .max(0.0) as u32;
        let max_y = vertices
            .iter()
            .map(|p| p.y)
            .fold(f32::NEG_INFINITY, f32::max)
            .min(h as f32 - 1.0) as u32;

        let layer = self.active_layer_mut()?;
        let n = vertices.len();

        // Scanline fill
        for y in min_y..=max_y {
            let scan_y = y as f32 + 0.5;
            let mut intersections = Vec::new();

            for i in 0..n {
                let j = (i + 1) % n;
                let (y0, y1) = (vertices[i].y, vertices[j].y);
                let (x0, x1) = (vertices[i].x, vertices[j].x);

                if (y0 <= scan_y && y1 > scan_y) || (y1 <= scan_y && y0 > scan_y) {
                    let t = (scan_y - y0) / (y1 - y0);
                    intersections.push(x0 + t * (x1 - x0));
                }
            }

            intersections.sort_by(|a, b| a.partial_cmp(b).unwrap());

            for pair in intersections.chunks(2) {
                if pair.len() < 2 {
                    break;
                }
                let x_start = (pair[0].max(0.0) as u32).min(w - 1);
                let x_end = (pair[1].min(w as f32 - 1.0) as u32).min(w - 1);
                for x in x_start..=x_end {
                    let idx = ((y * w + x) * 4) as usize;
                    alpha_blend_pixel(&mut layer.pixels, idx, rgba, BlendMode::Normal);
                }
            }
        }

        Ok(())
    }

    fn set_paper_grain(&mut self, grain_type: &PaperGrainType, intensity: f32) {
        let w = self.width;
        let h = self.height;
        let intensity = intensity.clamp(0.0, 1.0);
        self.paper_grain_intensity = intensity;

        match grain_type {
            PaperGrainType::None => {
                self.paper_grain = None;
                self.paper_grain_intensity = 0.0;
            }
            _ => {
                let pixel_count = (w * h) as usize;
                let mut grain = vec![1.0f32; pixel_count];
                for y in 0..h {
                    for x in 0..w {
                        let idx = (y * w + x) as usize;
                        let v = generate_grain_value(x, y, grain_type);
                        grain[idx] = 1.0 - intensity * (1.0 - v);
                    }
                }
                self.paper_grain = Some(grain);
            }
        }
    }

    fn diffuse_layer(&mut self, steps: u32, strength: f32) {
        let steps = steps.clamp(1, 50);
        let strength = strength.clamp(0.0, 1.0);
        let w = self.width as usize;
        let h = self.height as usize;
        let name = self.active_layer.clone();
        let layer = self.layers.iter_mut().find(|l| l.name == name).unwrap();

        let spread = strength * 0.25;

        for _ in 0..steps {
            let prev = layer.pixels.clone();

            for y in 1..(h - 1) {
                for x in 1..(w - 1) {
                    let ci = (y * w + x) * 4;
                    let ca = prev[ci + 3] as f32 / 255.0;
                    if ca <= 0.001 {
                        continue;
                    }

                    let neighbors = [
                        ((y - 1) * w + x) * 4,
                        ((y + 1) * w + x) * 4,
                        (y * w + x - 1) * 4,
                        (y * w + x + 1) * 4,
                    ];

                    for &ni in &neighbors {
                        let na = prev[ni + 3] as f32 / 255.0;
                        if na >= ca {
                            continue;
                        }
                        let transfer = spread * (ca - na);
                        if transfer < 0.004 {
                            continue;
                        }
                        for c in 0..3 {
                            let src_c = prev[ci + c] as f32;
                            let dst_c = layer.pixels[ni + c] as f32;
                            layer.pixels[ni + c] =
                                (dst_c + (src_c - dst_c) * transfer).clamp(0.0, 255.0) as u8;
                        }
                        let dst_a = layer.pixels[ni + 3] as f32 / 255.0;
                        let new_a = dst_a + transfer * (1.0 - dst_a);
                        layer.pixels[ni + 3] = (new_a * 255.0).clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    }

    // -- shape primitives ----------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn draw_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        fill: Option<&str>,
        stroke: Option<&str>,
        stroke_width: f32,
        opacity: f32,
    ) -> anyhow::Result<()> {
        let cw = self.width;
        let ch = self.height;
        let r = radius.max(0.0).min(w / 2.0).min(h / 2.0);

        if let Some(fill_hex) = fill {
            let rgba = parse_hex_rgba(fill_hex, opacity)?;
            let layer = self.active_layer_mut()?;
            if r < 0.5 {
                let y0 = (y.max(0.0) as u32).min(ch);
                let y1 = ((y + h).min(ch as f32).max(0.0) as u32).min(ch);
                let x0 = (x.max(0.0) as u32).min(cw);
                let x1 = ((x + w).min(cw as f32).max(0.0) as u32).min(cw);
                for py in y0..y1 {
                    for px in x0..x1 {
                        let idx = ((py * cw + px) * 4) as usize;
                        alpha_blend_pixel(&mut layer.pixels, idx, rgba, BlendMode::Normal);
                    }
                }
            } else {
                Self::fill_rounded_rect(&mut layer.pixels, cw, ch, x, y, w, h, r, rgba);
            }
        }

        if let Some(stroke_hex) = stroke {
            let rgba = parse_hex_rgba(stroke_hex, opacity)?;
            let layer = self.active_layer_mut()?;
            if r < 0.5 {
                Self::stroke_sharp_rect(&mut layer.pixels, cw, ch, x, y, w, h, stroke_width, rgba);
            } else {
                Self::stroke_rounded_rect(
                    &mut layer.pixels,
                    cw,
                    ch,
                    x,
                    y,
                    w,
                    h,
                    r,
                    stroke_width,
                    rgba,
                );
            }
        }

        if fill.is_none() && stroke.is_none() {
            let rgba = parse_hex_rgba("#000000", opacity)?;
            let layer = self.active_layer_mut()?;
            Self::stroke_sharp_rect(&mut layer.pixels, cw, ch, x, y, w, h, stroke_width, rgba);
        }

        Ok(())
    }

    fn fill_rounded_rect(
        pixels: &mut [u8],
        cw: u32,
        ch: u32,
        rx: f32,
        ry: f32,
        rw: f32,
        rh: f32,
        radius: f32,
        rgba: [u8; 4],
    ) {
        let y0 = ry.floor().max(0.0) as i32;
        let y1 = ((ry + rh).ceil().min(ch as f32) as i32).min(ch as i32);
        let x0 = rx.floor().max(0.0) as i32;
        let x1 = ((rx + rw).ceil().min(cw as f32) as i32).min(cw as i32);

        for py in y0..y1 {
            for px in x0..x1 {
                let coverage = Self::rounded_rect_fill_coverage(px, py, rx, ry, rw, rh, radius);
                if coverage > 0.0 {
                    let idx = ((py as u32 * cw + px as u32) * 4) as usize;
                    alpha_blend_pixel_coverage(pixels, idx, rgba, coverage, BlendMode::Normal);
                }
            }
        }
    }

    fn stroke_sharp_rect(
        pixels: &mut [u8],
        cw: u32,
        ch: u32,
        rx: f32,
        ry: f32,
        rw: f32,
        rh: f32,
        sw: f32,
        rgba: [u8; 4],
    ) {
        let half = sw / 2.0;
        let edges: [(f32, f32, f32, f32); 4] = [
            (rx - half, ry - half, rw + sw, sw),      // top
            (rx - half, ry + rh - half, rw + sw, sw), // bottom
            (rx - half, ry + half, sw, rh - sw),      // left
            (rx + rw - half, ry + half, sw, rh - sw), // right
        ];
        for (ex, ey, ew, eh) in edges {
            let y0 = (ey.max(0.0) as u32).min(ch);
            let y1 = (((ey + eh).min(ch as f32).max(0.0)) as u32).min(ch);
            let x0 = (ex.max(0.0) as u32).min(cw);
            let x1 = (((ex + ew).min(cw as f32).max(0.0)) as u32).min(cw);
            for py in y0..y1 {
                for px in x0..x1 {
                    let idx = ((py * cw + px) * 4) as usize;
                    alpha_blend_pixel(pixels, idx, rgba, BlendMode::Normal);
                }
            }
        }
    }

    fn stroke_rounded_rect(
        pixels: &mut [u8],
        cw: u32,
        ch: u32,
        rx: f32,
        ry: f32,
        rw: f32,
        rh: f32,
        radius: f32,
        sw: f32,
        rgba: [u8; 4],
    ) {
        let half = sw / 2.0;
        let outer_x = rx - half;
        let outer_y = ry - half;
        let outer_w = rw + sw;
        let outer_h = rh + sw;
        let outer_r = radius + half;
        let inner_r = (radius - half).max(0.0);

        let y0 = outer_y.max(0.0) as i32;
        let y1 = ((outer_y + outer_h).min(ch as f32) as i32).min(ch as i32);
        let x0 = outer_x.max(0.0) as i32;
        let x1 = ((outer_x + outer_w).min(cw as f32) as i32).min(cw as i32);

        for py in y0..y1 {
            for px in x0..x1 {
                let coverage = Self::rounded_rect_stroke_coverage(
                    px,
                    py,
                    outer_x,
                    outer_y,
                    outer_w,
                    outer_h,
                    outer_r,
                    rx + half,
                    ry + half,
                    rw - sw,
                    rh - sw,
                    inner_r,
                );
                if coverage > 0.0 {
                    let idx = ((py as u32 * cw + px as u32) * 4) as usize;
                    alpha_blend_pixel_coverage(pixels, idx, rgba, coverage, BlendMode::Normal);
                }
            }
        }
    }

    #[inline]
    fn rounded_rect_fill_coverage(
        px: i32,
        py: i32,
        rx: f32,
        ry: f32,
        rw: f32,
        rh: f32,
        radius: f32,
    ) -> f32 {
        const OFFSETS: [(f32, f32); 4] = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];
        let mut hits = 0u8;
        let pxf = px as f32;
        let pyf = py as f32;
        for (ox, oy) in OFFSETS {
            if Self::point_in_rounded_rect(pxf + ox, pyf + oy, rx, ry, rw, rh, radius) {
                hits += 1;
            }
        }
        hits as f32 / OFFSETS.len() as f32
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    fn rounded_rect_stroke_coverage(
        px: i32,
        py: i32,
        outer_x: f32,
        outer_y: f32,
        outer_w: f32,
        outer_h: f32,
        outer_r: f32,
        inner_x: f32,
        inner_y: f32,
        inner_w: f32,
        inner_h: f32,
        inner_r: f32,
    ) -> f32 {
        const OFFSETS: [(f32, f32); 4] = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];
        let mut hits = 0u8;
        let pxf = px as f32;
        let pyf = py as f32;
        for (ox, oy) in OFFSETS {
            let sx = pxf + ox;
            let sy = pyf + oy;
            let in_outer =
                Self::point_in_rounded_rect(sx, sy, outer_x, outer_y, outer_w, outer_h, outer_r);
            let in_inner =
                Self::point_in_rounded_rect(sx, sy, inner_x, inner_y, inner_w, inner_h, inner_r);
            if in_outer && !in_inner {
                hits += 1;
            }
        }
        hits as f32 / OFFSETS.len() as f32
    }

    fn point_in_rounded_rect(px: f32, py: f32, rx: f32, ry: f32, rw: f32, rh: f32, r: f32) -> bool {
        if px < rx || px > rx + rw || py < ry || py > ry + rh {
            return false;
        }
        if r < 0.5 {
            return true;
        }
        // Check each corner: if the point is in a corner square, test against the arc
        let (left, right, top, bottom) = (rx + r, rx + rw - r, ry + r, ry + rh - r);
        if px < left && py < top {
            let dx = px - left;
            let dy = py - top;
            return dx * dx + dy * dy <= r * r;
        }
        if px > right && py < top {
            let dx = px - right;
            let dy = py - top;
            return dx * dx + dy * dy <= r * r;
        }
        if px < left && py > bottom {
            let dx = px - left;
            let dy = py - bottom;
            return dx * dx + dy * dy <= r * r;
        }
        if px > right && py > bottom {
            let dx = px - right;
            let dy = py - bottom;
            return dx * dx + dy * dy <= r * r;
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_ellipse(
        &mut self,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        fill: Option<&str>,
        stroke: Option<&str>,
        stroke_width: f32,
        opacity: f32,
    ) -> anyhow::Result<()> {
        let cw = self.width;
        let ch = self.height;

        if let Some(fill_hex) = fill {
            let rgba = parse_hex_rgba(fill_hex, opacity)?;
            let layer = self.active_layer_mut()?;
            Self::fill_ellipse_pixels(&mut layer.pixels, cw, ch, cx, cy, rx, ry, rgba);
        }

        if let Some(stroke_hex) = stroke {
            let rgba = parse_hex_rgba(stroke_hex, opacity)?;
            let layer = self.active_layer_mut()?;
            let half = stroke_width / 2.0;
            let outer_rx = rx + half;
            let outer_ry = ry + half;
            let inner_rx = (rx - half).max(0.0);
            let inner_ry = (ry - half).max(0.0);

            let y0 = ((cy - outer_ry).max(0.0) as i32).max(0);
            let y1 = ((cy + outer_ry).min(ch as f32) as i32).min(ch as i32);
            let x0 = ((cx - outer_rx).max(0.0) as i32).max(0);
            let x1 = ((cx + outer_rx).min(cw as f32) as i32).min(cw as i32);

            for py in y0..y1 {
                for px in x0..x1 {
                    let fx = px as f32 + 0.5 - cx;
                    let fy = py as f32 + 0.5 - cy;
                    let d_outer =
                        (fx / outer_rx) * (fx / outer_rx) + (fy / outer_ry) * (fy / outer_ry);
                    let d_inner = if inner_rx > 0.0 && inner_ry > 0.0 {
                        (fx / inner_rx) * (fx / inner_rx) + (fy / inner_ry) * (fy / inner_ry)
                    } else {
                        0.0
                    };
                    if d_outer <= 1.0 && d_inner >= 1.0 {
                        let idx = ((py as u32 * cw + px as u32) * 4) as usize;
                        alpha_blend_pixel(&mut layer.pixels, idx, rgba, BlendMode::Normal);
                    }
                }
            }
        }

        if fill.is_none() && stroke.is_none() {
            let rgba = parse_hex_rgba("#000000", opacity)?;
            let layer = self.active_layer_mut()?;
            Self::stroke_ellipse_pixels(
                &mut layer.pixels,
                cw,
                ch,
                cx,
                cy,
                rx,
                ry,
                stroke_width,
                rgba,
            );
        }

        Ok(())
    }

    fn fill_ellipse_pixels(
        pixels: &mut [u8],
        cw: u32,
        ch: u32,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        rgba: [u8; 4],
    ) {
        let y0 = ((cy - ry).max(0.0) as i32).max(0);
        let y1 = ((cy + ry).min(ch as f32) as i32).min(ch as i32);
        let x0 = ((cx - rx).max(0.0) as i32).max(0);
        let x1 = ((cx + rx).min(cw as f32) as i32).min(cw as i32);

        for py in y0..y1 {
            for px in x0..x1 {
                let fx = (px as f32 + 0.5 - cx) / rx;
                let fy = (py as f32 + 0.5 - cy) / ry;
                if fx * fx + fy * fy <= 1.0 {
                    let idx = ((py as u32 * cw + px as u32) * 4) as usize;
                    alpha_blend_pixel(pixels, idx, rgba, BlendMode::Normal);
                }
            }
        }
    }

    fn stroke_ellipse_pixels(
        pixels: &mut [u8],
        cw: u32,
        ch: u32,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        sw: f32,
        rgba: [u8; 4],
    ) {
        let half = sw / 2.0;
        let outer_rx = rx + half;
        let outer_ry = ry + half;
        let inner_rx = (rx - half).max(0.0);
        let inner_ry = (ry - half).max(0.0);

        let y0 = ((cy - outer_ry).max(0.0) as i32).max(0);
        let y1 = ((cy + outer_ry).min(ch as f32) as i32).min(ch as i32);
        let x0 = ((cx - outer_rx).max(0.0) as i32).max(0);
        let x1 = ((cx + outer_rx).min(cw as f32) as i32).min(cw as i32);

        for py in y0..y1 {
            for px in x0..x1 {
                let fx = px as f32 + 0.5 - cx;
                let fy = py as f32 + 0.5 - cy;
                let d_outer = (fx / outer_rx) * (fx / outer_rx) + (fy / outer_ry) * (fy / outer_ry);
                let d_inner = if inner_rx > 0.0 && inner_ry > 0.0 {
                    (fx / inner_rx) * (fx / inner_rx) + (fy / inner_ry) * (fy / inner_ry)
                } else {
                    0.0
                };
                if d_outer <= 1.0 && d_inner >= 1.0 {
                    let idx = ((py as u32 * cw + px as u32) * 4) as usize;
                    alpha_blend_pixel(pixels, idx, rgba, BlendMode::Normal);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_line(
        &mut self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        width: f32,
        color: &str,
        opacity: f32,
    ) -> anyhow::Result<()> {
        let rgba = parse_hex_rgba(color, opacity)?;
        let cw = self.width;
        let ch = self.height;
        let layer = self.active_layer_mut()?;
        Self::rasterize_thick_line(&mut layer.pixels, cw, ch, x1, y1, x2, y2, width, rgba);
        Ok(())
    }

    fn rasterize_thick_line(
        pixels: &mut [u8],
        cw: u32,
        ch: u32,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        width: f32,
        rgba: [u8; 4],
    ) {
        let dx = x2 - x1;
        let dy = y2 - y1;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 0.001 {
            return;
        }
        let nx = -dy / len;
        let ny = dx / len;
        let half = width / 2.0;

        let corners = [
            (x1 + nx * half, y1 + ny * half),
            (x1 - nx * half, y1 - ny * half),
            (x2 - nx * half, y2 - ny * half),
            (x2 + nx * half, y2 + ny * half),
        ];

        let min_x = corners
            .iter()
            .map(|c| c.0)
            .fold(f32::INFINITY, f32::min)
            .max(0.0) as i32;
        let max_x = corners
            .iter()
            .map(|c| c.0)
            .fold(f32::NEG_INFINITY, f32::max)
            .min(cw as f32 - 1.0) as i32;
        let min_y = corners
            .iter()
            .map(|c| c.1)
            .fold(f32::INFINITY, f32::min)
            .max(0.0) as i32;
        let max_y = corners
            .iter()
            .map(|c| c.1)
            .fold(f32::NEG_INFINITY, f32::max)
            .min(ch as f32 - 1.0) as i32;

        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let fx = px as f32 + 0.5;
                let fy = py as f32 + 0.5;
                if Self::point_in_quad(fx, fy, &corners) {
                    let idx = ((py as u32 * cw + px as u32) * 4) as usize;
                    alpha_blend_pixel(pixels, idx, rgba, BlendMode::Normal);
                }
            }
        }
    }

    fn point_in_quad(px: f32, py: f32, quad: &[(f32, f32); 4]) -> bool {
        let mut all_pos = true;
        let mut all_neg = true;
        for i in 0..4 {
            let j = (i + 1) % 4;
            let ex = quad[j].0 - quad[i].0;
            let ey = quad[j].1 - quad[i].1;
            let cross = ex * (py - quad[i].1) - ey * (px - quad[i].0);
            if cross > 0.0 {
                all_neg = false;
            }
            if cross < 0.0 {
                all_pos = false;
            }
        }
        all_pos || all_neg
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_arrow(
        &mut self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        width: f32,
        color: &str,
        head_size: f32,
        opacity: f32,
    ) -> anyhow::Result<()> {
        let rgba = parse_hex_rgba(color, opacity)?;
        let cw = self.width;
        let ch = self.height;

        let dx = x2 - x1;
        let dy = y2 - y1;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 0.001 {
            return Ok(());
        }
        let ux = dx / len;
        let uy = dy / len;

        let shaft_end_x = x2 - ux * head_size;
        let shaft_end_y = y2 - uy * head_size;

        let layer = self.active_layer_mut()?;
        Self::rasterize_thick_line(
            &mut layer.pixels,
            cw,
            ch,
            x1,
            y1,
            shaft_end_x,
            shaft_end_y,
            width,
            rgba,
        );

        let nx = -uy;
        let ny = ux;
        let base_half = head_size * 0.5;
        let arrow_verts = [
            Point::new(x2, y2, 1.0),
            Point::new(
                shaft_end_x + nx * base_half,
                shaft_end_y + ny * base_half,
                1.0,
            ),
            Point::new(
                shaft_end_x - nx * base_half,
                shaft_end_y - ny * base_half,
                1.0,
            ),
        ];

        Self::fill_polygon_static(&mut layer.pixels, cw, ch, &arrow_verts, rgba);
        Ok(())
    }

    fn fill_polygon_static(pixels: &mut [u8], cw: u32, ch: u32, vertices: &[Point], rgba: [u8; 4]) {
        let min_y = vertices
            .iter()
            .map(|p| p.y)
            .fold(f32::INFINITY, f32::min)
            .max(0.0) as u32;
        let max_y = vertices
            .iter()
            .map(|p| p.y)
            .fold(f32::NEG_INFINITY, f32::max)
            .min(ch as f32 - 1.0) as u32;
        let n = vertices.len();

        for y in min_y..=max_y {
            let scan_y = y as f32 + 0.5;
            let mut intersections = Vec::new();
            for i in 0..n {
                let j = (i + 1) % n;
                let (y0, y1) = (vertices[i].y, vertices[j].y);
                let (x0, x1) = (vertices[i].x, vertices[j].x);
                if (y0 <= scan_y && y1 > scan_y) || (y1 <= scan_y && y0 > scan_y) {
                    let t = (scan_y - y0) / (y1 - y0);
                    intersections.push(x0 + t * (x1 - x0));
                }
            }
            intersections.sort_by(|a, b| a.partial_cmp(b).unwrap());
            for pair in intersections.chunks(2) {
                if pair.len() < 2 {
                    break;
                }
                let x_start = (pair[0].max(0.0) as u32).min(cw - 1);
                let x_end = (pair[1].min(cw as f32 - 1.0) as u32).min(cw - 1);
                for x in x_start..=x_end {
                    let idx = ((y * cw + x) * 4) as usize;
                    alpha_blend_pixel(pixels, idx, rgba, BlendMode::Normal);
                }
            }
        }
    }

    // -- effects: gradient, shadow, blur ------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn draw_gradient(
        &mut self,
        gradient_type: &str,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        radius: f32,
        color_start: &str,
        color_end: &str,
        opacity: f32,
    ) -> anyhow::Result<()> {
        let c0 = parse_hex_rgb(color_start)?;
        let c1 = parse_hex_rgb(color_end)?;
        let alpha = opacity.clamp(0.0, 1.0);
        let w = self.width;
        let h = self.height;
        let layer = self.active_layer_mut()?;

        match gradient_type {
            "linear" => {
                let dx = x2 - x1;
                let dy = y2 - y1;
                let len_sq = dx * dx + dy * dy;
                if len_sq < 0.001 {
                    return Ok(());
                }

                for py in 0..h {
                    for px in 0..w {
                        let fx = px as f32 + 0.5 - x1;
                        let fy = py as f32 + 0.5 - y1;
                        let t = ((fx * dx + fy * dy) / len_sq).clamp(0.0, 1.0);
                        let r = lerp(c0[0] as f32, c1[0] as f32, t).round() as u8;
                        let g = lerp(c0[1] as f32, c1[1] as f32, t).round() as u8;
                        let b = lerp(c0[2] as f32, c1[2] as f32, t).round() as u8;
                        let a = (alpha * 255.0).round() as u8;
                        let idx = ((py * w + px) * 4) as usize;
                        alpha_blend_pixel(&mut layer.pixels, idx, [r, g, b, a], BlendMode::Normal);
                    }
                }
            }
            "radial" => {
                let r_max = if radius > 0.0 {
                    radius
                } else {
                    let corners = [
                        (0.0f32, 0.0f32),
                        (w as f32, 0.0),
                        (0.0, h as f32),
                        (w as f32, h as f32),
                    ];
                    corners
                        .iter()
                        .map(|(cx, cy)| {
                            let dx = cx - x1;
                            let dy = cy - y1;
                            (dx * dx + dy * dy).sqrt()
                        })
                        .fold(0.0f32, f32::max)
                };
                if r_max < 0.001 {
                    return Ok(());
                }

                for py in 0..h {
                    for px in 0..w {
                        let fx = px as f32 + 0.5 - x1;
                        let fy = py as f32 + 0.5 - y1;
                        let dist = (fx * fx + fy * fy).sqrt();
                        let t = (dist / r_max).clamp(0.0, 1.0);
                        let r = lerp(c0[0] as f32, c1[0] as f32, t).round() as u8;
                        let g = lerp(c0[1] as f32, c1[1] as f32, t).round() as u8;
                        let b = lerp(c0[2] as f32, c1[2] as f32, t).round() as u8;
                        let a = (alpha * 255.0).round() as u8;
                        let idx = ((py * w + px) * 4) as usize;
                        alpha_blend_pixel(&mut layer.pixels, idx, [r, g, b, a], BlendMode::Normal);
                    }
                }
            }
            _ => anyhow::bail!(
                "gradient_type must be 'linear' or 'radial', got '{}'",
                gradient_type
            ),
        }
        Ok(())
    }

    fn apply_shadow(
        &mut self,
        offset_x: f32,
        offset_y: f32,
        blur_radius: f32,
        color: &str,
        opacity: f32,
    ) -> anyhow::Result<()> {
        let [sr, sg, sb] = parse_hex_rgb(color)?;
        let alpha = opacity.clamp(0.0, 1.0);
        let w = self.width as i32;
        let h = self.height as i32;
        let uw = self.width;
        let name = self.active_layer.clone();
        let layer = self
            .layers
            .iter()
            .find(|l| l.name == name)
            .ok_or_else(|| StorySeedError::LayerNotFound(name.clone()))?;

        let mut shadow_alpha = vec![0.0f32; (uw * self.height) as usize];
        let ox = offset_x.round() as i32;
        let oy = offset_y.round() as i32;

        for y in 0..h {
            for x in 0..w {
                let src_a =
                    layer.pixels[((y as u32 * uw + x as u32) * 4 + 3) as usize] as f32 / 255.0;
                if src_a < 0.004 {
                    continue;
                }
                let sx = x + ox;
                let sy = y + oy;
                if sx >= 0 && sx < w && sy >= 0 && sy < h {
                    let idx = (sy as u32 * uw + sx as u32) as usize;
                    shadow_alpha[idx] = shadow_alpha[idx].max(src_a * alpha);
                }
            }
        }

        if blur_radius > 0.5 {
            box_blur_f32(&mut shadow_alpha, uw, self.height, blur_radius);
        }

        let layer = self.layers.iter_mut().find(|l| l.name == name).unwrap();
        let pixel_count = (uw * self.height) as usize;

        let orig = layer.pixels.clone();

        for i in 0..pixel_count {
            let sa = shadow_alpha[i];
            if sa < 0.004 {
                continue;
            }
            let a = (sa * 255.0).round() as u8;
            let idx = i * 4;
            alpha_blend_pixel(&mut layer.pixels, idx, [sr, sg, sb, a], BlendMode::Normal);
        }

        for i in 0..pixel_count {
            let idx = i * 4;
            let oa = orig[idx + 3];
            if oa == 0 {
                continue;
            }
            layer.pixels[idx] = orig[idx];
            layer.pixels[idx + 1] = orig[idx + 1];
            layer.pixels[idx + 2] = orig[idx + 2];
            layer.pixels[idx + 3] = orig[idx + 3];

            let sa = shadow_alpha[i];
            if sa > 0.004 {
                let behind_a = (sa * 255.0).round() as u8;
                let combined = [sr, sg, sb, behind_a];
                let final_a = combined[3] as f32 / 255.0
                    + oa as f32 / 255.0 * (1.0 - combined[3] as f32 / 255.0);
                if final_a > 0.0 {
                    for c in 0..3 {
                        let sc = orig[idx + c] as f32 / 255.0;
                        let dc = combined[c] as f32 / 255.0;
                        let out = (sc * (oa as f32 / 255.0)
                            + dc * (combined[3] as f32 / 255.0) * (1.0 - oa as f32 / 255.0))
                            / final_a;
                        layer.pixels[idx + c] = (out * 255.0).round().clamp(0.0, 255.0) as u8;
                    }
                    layer.pixels[idx + 3] = (final_a * 255.0).round().clamp(0.0, 255.0) as u8;
                }
            }
        }

        Ok(())
    }

    fn apply_blur(&mut self, radius: f32) {
        let radius = radius.max(0.0);
        if radius < 0.5 {
            return;
        }
        let w = self.width;
        let h = self.height;
        let name = self.active_layer.clone();
        let layer = self.layers.iter_mut().find(|l| l.name == name).unwrap();

        let mut r_ch = vec![0.0f32; (w * h) as usize];
        let mut g_ch = vec![0.0f32; (w * h) as usize];
        let mut b_ch = vec![0.0f32; (w * h) as usize];
        let mut a_ch = vec![0.0f32; (w * h) as usize];

        for i in 0..(w * h) as usize {
            let idx = i * 4;
            r_ch[i] = layer.pixels[idx] as f32;
            g_ch[i] = layer.pixels[idx + 1] as f32;
            b_ch[i] = layer.pixels[idx + 2] as f32;
            a_ch[i] = layer.pixels[idx + 3] as f32;
        }

        box_blur_f32(&mut r_ch, w, h, radius);
        box_blur_f32(&mut g_ch, w, h, radius);
        box_blur_f32(&mut b_ch, w, h, radius);
        box_blur_f32(&mut a_ch, w, h, radius);

        for i in 0..(w * h) as usize {
            let idx = i * 4;
            layer.pixels[idx] = r_ch[i].round().clamp(0.0, 255.0) as u8;
            layer.pixels[idx + 1] = g_ch[i].round().clamp(0.0, 255.0) as u8;
            layer.pixels[idx + 2] = b_ch[i].round().clamp(0.0, 255.0) as u8;
            layer.pixels[idx + 3] = a_ch[i].round().clamp(0.0, 255.0) as u8;
        }
    }

    fn draw_polygon(
        &mut self,
        cx: f32,
        cy: f32,
        r: f32,
        sides: u32,
        rotation: f32,
        fill: Option<&str>,
        stroke: Option<&str>,
        stroke_width: f32,
        opacity: f32,
    ) -> anyhow::Result<()> {
        if sides < 3 || r <= 0.0 {
            anyhow::bail!("polygon requires at least 3 sides and a positive radius");
        }
        let mut vertices = Vec::with_capacity(sides as usize);
        let rotation_rad = rotation.to_radians();
        for i in 0..sides {
            let angle = rotation_rad + i as f32 * std::f32::consts::TAU / sides as f32;
            vertices.push(Point::new(cx + r * angle.cos(), cy + r * angle.sin(), 1.0));
        }
        if let Some(fill_hex) = fill {
            self.fill_polygon(&vertices, fill_hex, opacity)?;
        }
        let stroke_hex = stroke.unwrap_or("#000000");
        if stroke.is_some() || fill.is_none() {
            for i in 0..vertices.len() {
                let a = vertices[i];
                let b = vertices[(i + 1) % vertices.len()];
                self.draw_line(a.x, a.y, b.x, b.y, stroke_width, stroke_hex, opacity)?;
            }
        }
        Ok(())
    }

    fn draw_bezier_stroke(
        &mut self,
        control_points: &[Point],
        brush: &Brush,
    ) -> anyhow::Result<()> {
        if !(control_points.len() == 3 || control_points.len() == 4) {
            anyhow::bail!("bezier requires exactly 3 (quadratic) or 4 (cubic) points");
        }
        let steps = 64usize;
        let sample_scalar = |t: f32, a: f32, b: f32, c: f32, d: Option<f32>| -> f32 {
            match d {
                Some(dv) => {
                    let mt = 1.0 - t;
                    mt.powi(3) * a
                        + 3.0 * mt.powi(2) * t * b
                        + 3.0 * mt * t.powi(2) * c
                        + t.powi(3) * dv
                }
                None => {
                    let mt = 1.0 - t;
                    mt.powi(2) * a + 2.0 * mt * t * b + t.powi(2) * c
                }
            }
        };

        let sampled = (0..=steps)
            .map(|i| {
                let t = i as f32 / steps as f32;
                let x = sample_scalar(
                    t,
                    control_points[0].x,
                    control_points[1].x,
                    control_points[2].x,
                    control_points.get(3).map(|p| p.x),
                );
                let y = sample_scalar(
                    t,
                    control_points[0].y,
                    control_points[1].y,
                    control_points[2].y,
                    control_points.get(3).map(|p| p.y),
                );
                let pressure = sample_scalar(
                    t,
                    control_points[0].pressure,
                    control_points[1].pressure,
                    control_points[2].pressure,
                    control_points.get(3).map(|p| p.pressure),
                );
                let opacity = match (
                    control_points[0].opacity,
                    control_points[1].opacity,
                    control_points[2].opacity,
                    control_points.get(3).and_then(|p| p.opacity),
                ) {
                    (Some(a), Some(b), Some(c), d) => Some(sample_scalar(t, a, b, c, d)),
                    _ => None,
                };
                Point {
                    x,
                    y,
                    pressure,
                    opacity,
                }
            })
            .collect::<Vec<_>>();
        self.draw_stroke(&sampled, brush)
    }

    fn smudge_stroke(&mut self, points: &[Point], size: f32, strength: f32) {
        let strength = strength.clamp(0.0, 1.0);
        let radius_base = size.max(1.0);
        let spacing_px = (radius_base * 0.25).max(1.0);
        let w = self.width as usize;
        let h = self.height as usize;
        let layer_name = self.active_layer.clone();
        let layer = self
            .layers
            .iter_mut()
            .find(|l| l.name == layer_name)
            .unwrap();
        let mut prev = points[0];

        for pt in points.iter().skip(1) {
            let dx = pt.x - prev.x;
            let dy = pt.y - prev.y;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 0.01 {
                prev = *pt;
                continue;
            }
            let steps = (dist / spacing_px).ceil().max(1.0) as usize;
            for i in 1..=steps {
                let t = i as f32 / steps as f32;
                let dst_x = prev.x + dx * t;
                let dst_y = prev.y + dy * t;
                let src_x = prev.x + dx * (t - 1.0 / steps as f32).max(0.0);
                let src_y = prev.y + dy * (t - 1.0 / steps as f32).max(0.0);
                let pressure = prev.pressure + (pt.pressure - prev.pressure) * t;
                let radius = (radius_base * pressure).max(1.0);
                let left = (dst_x - radius).floor().max(0.0) as usize;
                let right = (dst_x + radius).ceil().min(w as f32 - 1.0) as usize;
                let top = (dst_y - radius).floor().max(0.0) as usize;
                let bottom = (dst_y + radius).ceil().min(h as f32 - 1.0) as usize;
                for py in top..=bottom {
                    for px in left..=right {
                        let local_x = px as f32 + 0.5 - dst_x;
                        let local_y = py as f32 + 0.5 - dst_y;
                        if local_x * local_x + local_y * local_y > radius * radius {
                            continue;
                        }
                        let sample_x =
                            (src_x + local_x).round().clamp(0.0, w as f32 - 1.0) as usize;
                        let sample_y =
                            (src_y + local_y).round().clamp(0.0, h as f32 - 1.0) as usize;
                        let src_idx = (sample_y * w + sample_x) * 4;
                        let dst_idx = (py * w + px) * 4;
                        for c in 0..4 {
                            let src = layer.pixels[src_idx + c] as f32;
                            let dst = layer.pixels[dst_idx + c] as f32;
                            layer.pixels[dst_idx + c] =
                                (dst + (src - dst) * strength).round().clamp(0.0, 255.0) as u8;
                        }
                    }
                }
            }
            prev = *pt;
        }
    }

    /// Advance width in pixels using the same mixed fonts and kerning as draw_text.
    pub fn measure_text_width_str(text: &str, font_size: f32, bold: bool) -> f32 {
        let fonts = embedded_fonts();
        let px = font_size.max(1.0);
        let mut width = 0.0f32;
        let mut prev_char = None;
        for ch in text.chars() {
            let font = if ch.is_ascii() {
                if bold {
                    &fonts.bold
                } else {
                    &fonts.regular
                }
            } else {
                &fonts.cjk_regular
            };
            if let Some(prev) = prev_char {
                if let Some(k) = font.horizontal_kern(prev, ch, px) {
                    width += k;
                }
            }
            let metrics = font.metrics(ch, px);
            width += metrics.advance_width;
            prev_char = Some(ch);
        }
        width
    }

    fn measure_text_width(font: &fontdue::Font, text: &str, font_size: f32) -> f32 {
        let px = font_size.max(1.0);
        let mut width = 0.0;
        let mut prev_char = None;
        for ch in text.chars() {
            if let Some(prev) = prev_char {
                if let Some(kern) = font.horizontal_kern(prev, ch, px) {
                    width += kern;
                }
            }
            let metrics = font.metrics(ch, px);
            width += metrics.advance_width;
            prev_char = Some(ch);
        }
        width
    }

    fn wrap_text_lines(
        font: &fontdue::Font,
        text: &str,
        font_size: f32,
        max_width: f32,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            if paragraph.is_empty() {
                lines.push(String::new());
                continue;
            }
            let mut current = String::new();
            for word in paragraph.split_whitespace() {
                let candidate = if current.is_empty() {
                    word.to_string()
                } else {
                    format!("{current} {word}")
                };
                if Self::measure_text_width(font, &candidate, font_size) <= max_width
                    || current.is_empty()
                {
                    current = candidate;
                    continue;
                }
                lines.push(current);
                current = word.to_string();
                while Self::measure_text_width(font, &current, font_size) > max_width
                    && current.chars().count() > 1
                {
                    let mut chunk = String::new();
                    for ch in current.chars() {
                        let next = format!("{chunk}{ch}");
                        if !chunk.is_empty()
                            && Self::measure_text_width(font, &next, font_size) > max_width
                        {
                            lines.push(chunk);
                            chunk = ch.to_string();
                        } else {
                            chunk = next;
                        }
                    }
                    current = chunk;
                }
            }
            lines.push(current);
        }
        lines
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text_box(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        text: &str,
        font_size: f32,
        color: &str,
        font_weight: &str,
        align: &str,
        line_height: Option<f32>,
        opacity: f32,
    ) -> anyhow::Result<()> {
        let fonts = embedded_fonts();
        let font = if font_weight == "bold" {
            &fonts.bold
        } else {
            &fonts.regular
        };
        let bold = font_weight == "bold";
        let line_height = line_height.unwrap_or(font_size * 1.25).max(font_size);
        let max_lines = (height / line_height).floor().max(1.0) as usize;
        let lines = Self::wrap_text_lines(font, text, font_size, width.max(font_size));
        for (idx, line) in lines.into_iter().take(max_lines).enumerate() {
            let line_y = y + font_size + idx as f32 * line_height;
            if line_y > y + height {
                break;
            }
            let line_width = Self::measure_text_width_str(&line, font_size, bold);
            let draw_x = match align {
                "center" => x + (width - line_width).max(0.0) * 0.5,
                "right" => x + (width - line_width).max(0.0),
                _ => x,
            };
            self.draw_text(
                draw_x,
                line_y,
                &line,
                font_size,
                color,
                font_weight,
                "left",
                opacity,
            )?;
        }
        Ok(())
    }

    fn draw_text(
        &mut self,
        x: f32,
        y: f32,
        text: &str,
        font_size: f32,
        color: &str,
        font_weight: &str,
        align: &str,
        opacity: f32,
    ) -> anyhow::Result<()> {
        let [cr, cg, cb] = parse_hex_rgb(color)?;
        let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        let fonts = embedded_fonts();
        let px = font_size.max(1.0);

        let bold = font_weight == "bold";
        let start_x = match align {
            "center" => {
                let total_w = Self::measure_text_width_str(text, px, bold);
                x - total_w * 0.5
            }
            "right" => {
                let total_w = Self::measure_text_width_str(text, px, bold);
                x - total_w
            }
            _ => x,
        };

        let w = self.width as i32;
        let h = self.height as i32;
        let canvas_w = self.width;
        let layer = self.active_layer_mut()?;

        let mut cursor_x = start_x;
        let mut prev_char: Option<char> = None;

        for ch in text.chars() {
            if ch == '\n' {
                cursor_x = x;
                continue;
            }

            let is_ascii = ch.is_ascii();
            let font = if is_ascii {
                if font_weight == "bold" {
                    &fonts.bold
                } else {
                    &fonts.regular
                }
            } else {
                &fonts.cjk_regular
            };

            if let Some(prev) = prev_char {
                if let Some(k) = font.horizontal_kern(prev, ch, px) {
                    cursor_x += k;
                }
            }
            prev_char = Some(ch);

            let render_ch = if font.lookup_glyph_index(ch) == 0 && !ch.is_whitespace() {
                '\u{25A1}'
            } else {
                ch
            };

            let (metrics, bitmap) = font.rasterize(render_ch, px);
            if bitmap.is_empty() || metrics.width == 0 {
                cursor_x += metrics.advance_width;
                continue;
            }

            let gx = cursor_x.round() as i32 + metrics.xmin;
            let gy = y.round() as i32 - metrics.height as i32 - metrics.ymin;

            for row in 0..metrics.height {
                for col in 0..metrics.width {
                    let px_x = gx + col as i32;
                    let px_y = gy + row as i32;
                    if px_x < 0 || px_x >= w || px_y < 0 || px_y >= h {
                        continue;
                    }
                    let coverage = bitmap[row * metrics.width + col];
                    if coverage == 0 {
                        continue;
                    }
                    let a = ((coverage as u16 * alpha as u16) / 255) as u8;
                    let idx = ((px_y as u32 * canvas_w + px_x as u32) * 4) as usize;
                    alpha_blend_pixel(&mut layer.pixels, idx, [cr, cg, cb, a], BlendMode::Normal);
                }
            }

            cursor_x += metrics.advance_width;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Canvas store — manages multiple canvases
// ---------------------------------------------------------------------------

#[derive(Debug, Default)]
pub struct CanvasStore {
    canvases: HashMap<String, Canvas>,
}

impl CanvasStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn create(
        &mut self,
        width: u32,
        height: u32,
        dpi: u32,
        background: Option<&str>,
    ) -> anyhow::Result<&Canvas> {
        let canvas = Canvas::new(width, height, dpi, background)?;
        let id = canvas.id.clone();
        self.canvases.insert(id.clone(), canvas);
        Ok(self.canvases.get(&id).unwrap())
    }

    pub fn get(&self, id: &str) -> anyhow::Result<&Canvas> {
        self.canvases
            .get(id)
            .ok_or_else(|| StorySeedError::CanvasNotFound(id.to_string()).into())
    }

    pub fn get_mut(&mut self, id: &str) -> anyhow::Result<&mut Canvas> {
        self.canvases
            .get_mut(id)
            .ok_or_else(|| StorySeedError::CanvasNotFound(id.to_string()).into())
    }

    pub fn insert(&mut self, canvas: Canvas) {
        self.canvases.insert(canvas.id.clone(), canvas);
    }

    pub fn remove(&mut self, id: &str) -> bool {
        self.canvases.remove(id).is_some()
    }

    pub fn list(&self) -> Vec<CanvasInfo> {
        self.canvases.values().map(|c| c.info()).collect()
    }
}

// ---------------------------------------------------------------------------
// Deterministic pseudo-random for jitter & texture (no external RNG)
// ---------------------------------------------------------------------------

fn deterministic_hash(seed: u32) -> u32 {
    let mut h = seed;
    h ^= h >> 16;
    h = h.wrapping_mul(0x45d9f3b);
    h ^= h >> 16;
    h = h.wrapping_mul(0x45d9f3b);
    h ^= h >> 16;
    h
}

fn deterministic_hash_2d(x: u32, y: u32) -> u32 {
    deterministic_hash(
        x.wrapping_mul(374761393)
            .wrapping_add(y.wrapping_mul(668265263)),
    )
}

fn jitter_hash_channel(hash: u32, channel: u8) -> f32 {
    let shifted = hash.wrapping_shr(channel as u32 * 8);
    (shifted & 0xFF) as f32 / 255.0
}

// ---------------------------------------------------------------------------
// Procedural texture masks
// ---------------------------------------------------------------------------

const TEXTURE_SIZE: u32 = 64;

#[derive(Debug, Clone)]
struct TextureMask {
    data: Vec<f32>,
    size: u32,
}

/// Generate a procedural texture tile. Returns None for BrushTexture::None.
fn generate_texture_mask(texture: &BrushTexture) -> Option<TextureMask> {
    let s = TEXTURE_SIZE;
    match texture {
        BrushTexture::None => None,
        BrushTexture::Pencil => {
            let mut data = vec![0.0f32; (s * s) as usize];
            for y in 0..s {
                for x in 0..s {
                    let h = deterministic_hash_2d(x, y);
                    let noise = (h & 0xFF) as f32 / 255.0;
                    // Pencil: high base coverage with fine grain noise
                    data[(y * s + x) as usize] = 0.5 + 0.5 * noise;
                }
            }
            Some(TextureMask { data, size: s })
        }
        BrushTexture::Charcoal => {
            let mut data = vec![0.0f32; (s * s) as usize];
            for y in 0..s {
                for x in 0..s {
                    let h = deterministic_hash_2d(x, y);
                    let noise = (h & 0xFF) as f32 / 255.0;
                    // Charcoal: rough, uneven — lots of variation
                    let coarse_h = deterministic_hash_2d(x / 4, y / 4);
                    let coarse = (coarse_h & 0xFF) as f32 / 255.0;
                    data[(y * s + x) as usize] = (0.3 * noise + 0.7 * coarse).clamp(0.0, 1.0);
                }
            }
            Some(TextureMask { data, size: s })
        }
        BrushTexture::Chalk => {
            let mut data = vec![0.0f32; (s * s) as usize];
            for y in 0..s {
                for x in 0..s {
                    let h = deterministic_hash_2d(x, y);
                    let noise = (h & 0xFF) as f32 / 255.0;
                    // Chalk: dry, large grain — many holes
                    let threshold = 0.35;
                    data[(y * s + x) as usize] = if noise > threshold {
                        (noise - threshold) / (1.0 - threshold)
                    } else {
                        0.0
                    };
                }
            }
            Some(TextureMask { data, size: s })
        }
        BrushTexture::Spray => {
            let mut data = vec![0.0f32; (s * s) as usize];
            for y in 0..s {
                for x in 0..s {
                    let h = deterministic_hash_2d(x, y);
                    let noise = (h & 0xFF) as f32 / 255.0;
                    // Spray: scattered dots
                    data[(y * s + x) as usize] = if noise > 0.7 { 1.0 } else { 0.0 };
                }
            }
            Some(TextureMask { data, size: s })
        }
        BrushTexture::Bristle => {
            let mut data = vec![0.0f32; (s * s) as usize];
            for y in 0..s {
                for x in 0..s {
                    // Bristle: vertical stripes with slight noise
                    let stripe = ((x % 4) as f32 / 3.0).clamp(0.0, 1.0);
                    let h = deterministic_hash_2d(x, y);
                    let noise = (h & 0xFF) as f32 / 255.0 * 0.2;
                    data[(y * s + x) as usize] = (stripe + noise).clamp(0.0, 1.0);
                }
            }
            Some(TextureMask { data, size: s })
        }
    }
}

fn sample_texture(mask: &TextureMask, px: i32, py: i32) -> f32 {
    let s = mask.size as i32;
    let tx = ((px % s) + s) % s;
    let ty = ((py % s) + s) % s;
    mask.data[(ty * s + tx) as usize]
}

fn generate_grain_value(x: u32, y: u32, grain_type: &PaperGrainType) -> f32 {
    match grain_type {
        PaperGrainType::None => 1.0,
        PaperGrainType::Fine => {
            let h = deterministic_hash_2d(x, y);
            0.85 + (h & 0xFF) as f32 / 255.0 * 0.15
        }
        PaperGrainType::Medium => {
            let fine = deterministic_hash_2d(x, y);
            let coarse = deterministic_hash_2d(x / 3, y / 3);
            let f = (fine & 0xFF) as f32 / 255.0;
            let c = (coarse & 0xFF) as f32 / 255.0;
            0.6 + (f * 0.3 + c * 0.7) * 0.4
        }
        PaperGrainType::Coarse => {
            let fine = deterministic_hash_2d(x, y);
            let coarse = deterministic_hash_2d(x / 5, y / 5);
            let f = (fine & 0xFF) as f32 / 255.0;
            let c = (coarse & 0xFF) as f32 / 255.0;
            0.35 + (f * 0.2 + c * 0.8) * 0.65
        }
        PaperGrainType::Canvas => {
            let warp = ((x % 6) as f32 / 5.0 * std::f32::consts::PI).sin().abs();
            let weft = ((y % 6) as f32 / 5.0 * std::f32::consts::PI).sin().abs();
            let weave = (warp + weft) * 0.5;
            let noise = (deterministic_hash_2d(x, y) & 0xFF) as f32 / 255.0 * 0.1;
            (0.5 + weave * 0.4 + noise).clamp(0.0, 1.0)
        }
    }
}

// ---------------------------------------------------------------------------
// Math helpers
// ---------------------------------------------------------------------------

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_color(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    [
        lerp(a[0] as f32, b[0] as f32, t).round().clamp(0.0, 255.0) as u8,
        lerp(a[1] as f32, b[1] as f32, t).round().clamp(0.0, 255.0) as u8,
        lerp(a[2] as f32, b[2] as f32, t).round().clamp(0.0, 255.0) as u8,
    ]
}

fn compute_path_length(points: &[Point]) -> f32 {
    let mut total = 0.0f32;
    for pair in points.windows(2) {
        let dx = pair[1].x - pair[0].x;
        let dy = pair[1].y - pair[0].y;
        total += (dx * dx + dy * dy).sqrt();
    }
    total
}

// ---------------------------------------------------------------------------
// Pixel-level rendering helpers
// ---------------------------------------------------------------------------

/// Stamp a brush dab onto a per-stroke alpha accumulation buffer.
#[allow(clippy::too_many_arguments)]
fn stamp_to_alpha(
    stroke_alpha: &mut [f32],
    w: u32,
    h: u32,
    cx: f32,
    cy: f32,
    radius: f32,
    aspect: f32,
    angle_rad: f32,
    hardness: f32,
    flow: f32,
    opacity_cap: f32,
    texture_mask: &Option<TextureMask>,
    stamp_idx: u32,
    paper_grain: Option<&[f32]>,
    tip: Option<&TipImage>,
) {
    let r = radius.ceil() as i32;
    let left = (cx as i32 - r).max(0);
    let right = (cx as i32 + r).min(w as i32 - 1);
    let top = (cy as i32 - r).max(0);
    let bottom = (cy as i32 + r).min(h as i32 - 1);

    let cos_a = angle_rad.cos();
    let sin_a = angle_rad.sin();
    let inv_aspect = if aspect > 0.01 { 1.0 / aspect } else { 100.0 };

    let tex_offset_x = (deterministic_hash(stamp_idx.wrapping_mul(7)) & 0x3F) as i32;
    let tex_offset_y = (deterministic_hash(stamp_idx.wrapping_mul(13)) & 0x3F) as i32;

    for y in top..=bottom {
        for x in left..=right {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;

            let lx = dx * cos_a + dy * sin_a;
            let ly = (-dx * sin_a + dy * cos_a) * inv_aspect;
            let d2 = lx * lx + ly * ly;
            let r2 = radius * radius;

            let falloff = if let Some(t) = tip {
                // Custom tip: use un-aspect-corrected local coords for sampling
                let lx_raw = dx * cos_a + dy * sin_a;
                let ly_raw = -dx * sin_a + dy * cos_a;
                if d2 > r2 * 1.05 {
                    continue;
                } // small margin for interpolation
                sample_tip(t, lx_raw, ly_raw, radius)
            } else {
                if d2 > r2 {
                    continue;
                }
                let dist_ratio = d2.sqrt() / radius;
                compute_falloff(dist_ratio, hardness)
            };

            let tex_factor = match texture_mask {
                Some(mask) => sample_texture(mask, x + tex_offset_x, y + tex_offset_y),
                None => 1.0,
            };

            let grain_factor = match paper_grain {
                Some(g) => g[(y as u32 * w + x as u32) as usize],
                None => 1.0,
            };

            let deposit = flow * falloff * tex_factor * grain_factor;
            let idx = (y as u32 * w + x as u32) as usize;
            let current = stroke_alpha[idx];
            stroke_alpha[idx] = (current + deposit).min(opacity_cap);
        }
    }
}

/// Stamp with per-pixel color tracking for gradient strokes.
#[allow(clippy::too_many_arguments)]
fn stamp_to_alpha_colored(
    stroke_alpha: &mut [f32],
    stroke_r: &mut [f32],
    stroke_g: &mut [f32],
    stroke_b: &mut [f32],
    w: u32,
    h: u32,
    cx: f32,
    cy: f32,
    radius: f32,
    aspect: f32,
    angle_rad: f32,
    hardness: f32,
    flow: f32,
    opacity_cap: f32,
    texture_mask: &Option<TextureMask>,
    stamp_idx: u32,
    color: [u8; 3],
    paper_grain: Option<&[f32]>,
    tip: Option<&TipImage>,
) {
    let r = radius.ceil() as i32;
    let left = (cx as i32 - r).max(0);
    let right = (cx as i32 + r).min(w as i32 - 1);
    let top = (cy as i32 - r).max(0);
    let bottom = (cy as i32 + r).min(h as i32 - 1);

    let cos_a = angle_rad.cos();
    let sin_a = angle_rad.sin();
    let inv_aspect = if aspect > 0.01 { 1.0 / aspect } else { 100.0 };

    let tex_offset_x = (deterministic_hash(stamp_idx.wrapping_mul(7)) & 0x3F) as i32;
    let tex_offset_y = (deterministic_hash(stamp_idx.wrapping_mul(13)) & 0x3F) as i32;

    for y in top..=bottom {
        for x in left..=right {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;

            let lx = dx * cos_a + dy * sin_a;
            let ly = (-dx * sin_a + dy * cos_a) * inv_aspect;
            let d2 = lx * lx + ly * ly;
            let r2 = radius * radius;

            let falloff = if let Some(t) = tip {
                let lx_raw = dx * cos_a + dy * sin_a;
                let ly_raw = -dx * sin_a + dy * cos_a;
                if d2 > r2 * 1.05 {
                    continue;
                }
                sample_tip(t, lx_raw, ly_raw, radius)
            } else {
                if d2 > r2 {
                    continue;
                }
                let dist_ratio = d2.sqrt() / radius;
                compute_falloff(dist_ratio, hardness)
            };

            let tex_factor = match texture_mask {
                Some(mask) => sample_texture(mask, x + tex_offset_x, y + tex_offset_y),
                None => 1.0,
            };

            let grain_factor = match paper_grain {
                Some(g) => g[(y as u32 * w + x as u32) as usize],
                None => 1.0,
            };

            let deposit = flow * falloff * tex_factor * grain_factor;
            if deposit <= 0.0 {
                continue;
            }
            let idx = (y as u32 * w + x as u32) as usize;
            let old_a = stroke_alpha[idx];
            let new_a = (old_a + deposit).min(opacity_cap);
            let actual_deposit = new_a - old_a;
            if actual_deposit <= 0.0 {
                continue;
            }
            stroke_alpha[idx] = new_a;
            stroke_r[idx] += color[0] as f32 * actual_deposit;
            stroke_g[idx] += color[1] as f32 * actual_deposit;
            stroke_b[idx] += color[2] as f32 * actual_deposit;
        }
    }
}

fn compute_falloff(dist_ratio: f32, hardness: f32) -> f32 {
    if hardness >= 1.0 {
        1.0
    } else {
        let edge_start = hardness;
        if dist_ratio <= edge_start {
            1.0
        } else {
            let t = (dist_ratio - edge_start) / (1.0 - edge_start);
            (1.0 - t * t).max(0.0)
        }
    }
}

fn erase_circle(pixels: &mut [u8], w: u32, h: u32, cx: f32, cy: f32, radius: f32, hardness: f32) {
    let r = radius.ceil() as i32;
    let left = (cx as i32 - r).max(0);
    let right = (cx as i32 + r).min(w as i32 - 1);
    let top = (cy as i32 - r).max(0);
    let bottom = (cy as i32 + r).min(h as i32 - 1);
    let r2 = radius * radius;

    for y in top..=bottom {
        for x in left..=right {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let d2 = dx * dx + dy * dy;
            if d2 > r2 {
                continue;
            }

            let dist_ratio = d2.sqrt() / radius;
            let falloff = compute_falloff(dist_ratio, hardness);

            let idx = ((y as u32 * w + x as u32) * 4) as usize;
            let current_a = pixels[idx + 3] as f32 / 255.0;
            let new_a = (current_a - falloff).max(0.0);
            if new_a <= 0.0 {
                pixels[idx] = 0;
                pixels[idx + 1] = 0;
                pixels[idx + 2] = 0;
                pixels[idx + 3] = 0;
            } else {
                pixels[idx + 3] = (new_a * 255.0).round() as u8;
            }
        }
    }
}

fn validate_supersampling_factor(supersampling: Option<u8>) -> anyhow::Result<u32> {
    let factor = supersampling.unwrap_or(1);
    match factor {
        1 | 2 | 4 => Ok(factor as u32),
        _ => anyhow::bail!("supersampling must be one of: 1, 2, 4"),
    }
}

fn scale_points(points: &[Point], scale: f32) -> Vec<Point> {
    points
        .iter()
        .map(|p| Point {
            x: p.x * scale,
            y: p.y * scale,
            pressure: p.pressure,
            opacity: p.opacity,
        })
        .collect()
}

fn scale_brush(brush: &Brush, scale: f32) -> Brush {
    let mut out = brush.clone();
    out.size *= scale;
    out.size_end = out.size_end.map(|s| s * scale);
    out
}

fn scale_draw_command(cmd: &DrawCommand, scale: f32) -> DrawCommand {
    match cmd {
        DrawCommand::LayerCreate { name, opacity } => DrawCommand::LayerCreate {
            name: name.clone(),
            opacity: *opacity,
        },
        DrawCommand::LayerSelect { layer } => DrawCommand::LayerSelect {
            layer: layer.clone(),
        },
        DrawCommand::LayerSetOpacity { layer, opacity } => DrawCommand::LayerSetOpacity {
            layer: layer.clone(),
            opacity: *opacity,
        },
        DrawCommand::LayerSetVisible { layer, visible } => DrawCommand::LayerSetVisible {
            layer: layer.clone(),
            visible: *visible,
        },
        DrawCommand::Stroke { points, brush } => DrawCommand::Stroke {
            points: scale_points(points, scale),
            brush: scale_brush(brush, scale),
        },
        DrawCommand::CurveStroke { points, brush } => DrawCommand::CurveStroke {
            points: scale_points(points, scale),
            brush: scale_brush(brush, scale),
        },
        DrawCommand::Fur { points, length, color, opacity, strands, right, seed } => DrawCommand::Fur {
            points: scale_points(points, scale),
            length: length * scale,
            color: color.clone(),
            opacity: *opacity,
            strands: *strands,
            right: *right,
            seed: *seed,
        },
        DrawCommand::GraphiteLift { points, radius, opacity, passes } => DrawCommand::GraphiteLift {
            points: scale_points(points, scale),
            radius: radius * scale,
            opacity: *opacity,
            passes: *passes,
        },
        DrawCommand::GraphiteSmudge { points, radius, opacity } => DrawCommand::GraphiteSmudge {
            points: scale_points(points, scale),
            radius: radius * scale,
            opacity: *opacity,
        },
        DrawCommand::Graphite { points, radius, color, opacity, softness, grain, side, refined, buildup, tooth, flat, imprint, fine, feather, texture } => DrawCommand::Graphite {
            points: scale_points(points, scale),
            radius: radius * scale,
            color: color.clone(),
            opacity: *opacity,
            softness: *softness,
            grain: *grain,
            side: *side,
            refined: *refined,
            buildup: *buildup,
            tooth: *tooth,
            flat: *flat,
            imprint: *imprint,
            fine: *fine,
            feather: *feather,
            texture: *texture,
        },
        DrawCommand::Watercolor { points, radius, color, opacity, water, grain } => DrawCommand::Watercolor {
            points: scale_points(points, scale),
            radius: radius * scale,
            color: color.clone(),
            opacity: *opacity,
            water: *water,
            grain: *grain,
        },
        DrawCommand::Fill { color, opacity } => DrawCommand::Fill {
            color: color.clone(),
            opacity: *opacity,
        },
        DrawCommand::Erase {
            points,
            size,
            hardness,
        } => DrawCommand::Erase {
            points: scale_points(points, scale),
            size: *size * scale,
            hardness: *hardness,
        },
        DrawCommand::Scatter {
            cx,
            cy,
            rx,
            ry,
            count,
            brush,
            seed,
        } => DrawCommand::Scatter {
            cx: *cx * scale,
            cy: *cy * scale,
            rx: *rx * scale,
            ry: *ry * scale,
            count: *count,
            brush: scale_brush(brush, scale),
            seed: *seed,
        },
        DrawCommand::FillPath {
            vertices,
            color,
            opacity,
        } => DrawCommand::FillPath {
            vertices: scale_points(vertices, scale),
            color: color.clone(),
            opacity: *opacity,
        },
        DrawCommand::SmoothFill { vertices, color, opacity } => DrawCommand::SmoothFill {
            vertices: scale_points(vertices, scale),
            color: color.clone(),
            opacity: *opacity,
        },
        DrawCommand::LitFill { vertices, color, opacity, light, shadow, gloss } => DrawCommand::LitFill {
            vertices: scale_points(vertices, scale),
            color: color.clone(),
            opacity: *opacity,
            light: *light,
            shadow: *shadow,
            gloss: *gloss,
        },
        DrawCommand::Diffuse { steps, strength } => DrawCommand::Diffuse {
            steps: *steps,
            strength: *strength,
        },
        DrawCommand::SetPaperGrain { grain, intensity } => DrawCommand::SetPaperGrain {
            grain: grain.clone(),
            intensity: *intensity,
        },
        DrawCommand::Text {
            x,
            y,
            text,
            font_size,
            color,
            font_weight,
            align,
            opacity,
        } => DrawCommand::Text {
            x: *x * scale,
            y: *y * scale,
            text: text.clone(),
            font_size: *font_size * scale,
            color: color.clone(),
            font_weight: font_weight.clone(),
            align: align.clone(),
            opacity: *opacity,
        },
        DrawCommand::TextBox {
            x,
            y,
            width,
            height,
            text,
            font_size,
            color,
            font_weight,
            align,
            line_height,
            opacity,
        } => DrawCommand::TextBox {
            x: *x * scale,
            y: *y * scale,
            width: *width * scale,
            height: *height * scale,
            text: text.clone(),
            font_size: *font_size * scale,
            color: color.clone(),
            font_weight: font_weight.clone(),
            align: align.clone(),
            line_height: line_height.map(|v| v * scale),
            opacity: *opacity,
        },
        DrawCommand::Rect {
            x,
            y,
            width,
            height,
            radius,
            fill,
            stroke,
            stroke_width,
            opacity,
        } => DrawCommand::Rect {
            x: *x * scale,
            y: *y * scale,
            width: *width * scale,
            height: *height * scale,
            radius: *radius * scale,
            fill: fill.clone(),
            stroke: stroke.clone(),
            stroke_width: *stroke_width * scale,
            opacity: *opacity,
        },
        DrawCommand::Ellipse {
            cx,
            cy,
            rx,
            ry,
            fill,
            stroke,
            stroke_width,
            opacity,
        } => DrawCommand::Ellipse {
            cx: *cx * scale,
            cy: *cy * scale,
            rx: *rx * scale,
            ry: *ry * scale,
            fill: fill.clone(),
            stroke: stroke.clone(),
            stroke_width: *stroke_width * scale,
            opacity: *opacity,
        },
        DrawCommand::Line {
            x1,
            y1,
            x2,
            y2,
            width,
            color,
            opacity,
        } => DrawCommand::Line {
            x1: *x1 * scale,
            y1: *y1 * scale,
            x2: *x2 * scale,
            y2: *y2 * scale,
            width: *width * scale,
            color: color.clone(),
            opacity: *opacity,
        },
        DrawCommand::Arrow {
            x1,
            y1,
            x2,
            y2,
            width,
            color,
            head_size,
            opacity,
        } => DrawCommand::Arrow {
            x1: *x1 * scale,
            y1: *y1 * scale,
            x2: *x2 * scale,
            y2: *y2 * scale,
            width: *width * scale,
            color: color.clone(),
            head_size: head_size.map(|h| h * scale),
            opacity: *opacity,
        },
        DrawCommand::Polygon {
            cx,
            cy,
            r,
            sides,
            rotation,
            fill,
            stroke,
            stroke_width,
            opacity,
        } => DrawCommand::Polygon {
            cx: *cx * scale,
            cy: *cy * scale,
            r: *r * scale,
            sides: *sides,
            rotation: *rotation,
            fill: fill.clone(),
            stroke: stroke.clone(),
            stroke_width: *stroke_width * scale,
            opacity: *opacity,
        },
        DrawCommand::Bezier { points, brush } => DrawCommand::Bezier {
            points: scale_points(points, scale),
            brush: scale_brush(brush, scale),
        },
        DrawCommand::Gradient {
            gradient_type,
            x1,
            y1,
            x2,
            y2,
            radius,
            color_start,
            color_end,
            opacity,
        } => DrawCommand::Gradient {
            gradient_type: gradient_type.clone(),
            x1: *x1 * scale,
            y1: *y1 * scale,
            x2: *x2 * scale,
            y2: *y2 * scale,
            radius: *radius * scale,
            color_start: color_start.clone(),
            color_end: color_end.clone(),
            opacity: *opacity,
        },
        DrawCommand::Shadow {
            offset_x,
            offset_y,
            blur_radius,
            color,
            opacity,
        } => DrawCommand::Shadow {
            offset_x: *offset_x * scale,
            offset_y: *offset_y * scale,
            blur_radius: *blur_radius * scale,
            color: color.clone(),
            opacity: *opacity,
        },
        DrawCommand::Blur { radius } => DrawCommand::Blur {
            radius: *radius * scale,
        },
        DrawCommand::ClearLayer => DrawCommand::ClearLayer,
        DrawCommand::Translate { dx, dy } => DrawCommand::Translate {
            dx: *dx * scale,
            dy: *dy * scale,
        },
        DrawCommand::Rotate { cx, cy, angle } => DrawCommand::Rotate {
            cx: cx.map(|v| v * scale),
            cy: cy.map(|v| v * scale),
            angle: *angle,
        },
        DrawCommand::Scale { cx, cy, sx, sy } => DrawCommand::Scale {
            cx: cx.map(|v| v * scale),
            cy: cy.map(|v| v * scale),
            sx: *sx,
            sy: *sy,
        },
        DrawCommand::Flip { direction } => DrawCommand::Flip {
            direction: direction.clone(),
        },
        DrawCommand::Smudge {
            points,
            size,
            strength,
        } => DrawCommand::Smudge {
            points: scale_points(points, scale),
            size: *size * scale,
            strength: *strength,
        },
        DrawCommand::PathStroke { segments, brush } => DrawCommand::PathStroke {
            segments: scale_path_segments(segments, scale),
            brush: scale_brush(brush, scale),
        },
        DrawCommand::PathShape {
            segments,
            fill,
            stroke,
            stroke_width,
            opacity,
        } => DrawCommand::PathShape {
            segments: scale_path_segments(segments, scale),
            fill: fill.clone(),
            stroke: stroke.clone(),
            stroke_width: *stroke_width * scale,
            opacity: *opacity,
        },
        DrawCommand::Image {
            x,
            y,
            width,
            height,
            data,
            opacity,
        } => DrawCommand::Image {
            x: *x * scale,
            y: *y * scale,
            width: *width * scale,
            height: *height * scale,
            data: data.clone(),
            opacity: *opacity,
        },
        DrawCommand::ClipRect {
            x,
            y,
            width,
            height,
            radius,
        } => DrawCommand::ClipRect {
            x: *x * scale,
            y: *y * scale,
            width: *width * scale,
            height: *height * scale,
            radius: *radius * scale,
        },
        DrawCommand::ClipEllipse { cx, cy, rx, ry } => DrawCommand::ClipEllipse {
            cx: *cx * scale,
            cy: *cy * scale,
            rx: *rx * scale,
            ry: *ry * scale,
        },
        DrawCommand::ClipPath { vertices } => DrawCommand::ClipPath {
            vertices: scale_points(vertices, scale),
        },
        DrawCommand::MaskImage {
            x,
            y,
            width,
            height,
            data,
            invert,
        } => DrawCommand::MaskImage {
            x: *x * scale,
            y: *y * scale,
            width: *width * scale,
            height: *height * scale,
            data: data.clone(),
            invert: *invert,
        },
        DrawCommand::MaskLayer { layer, invert } => DrawCommand::MaskLayer {
            layer: layer.clone(),
            invert: *invert,
        },
    }
}

fn scale_path_segments(segments: &[PathSegment], scale: f32) -> Vec<PathSegment> {
    segments
        .iter()
        .map(|s| match s {
            PathSegment::MoveTo { x, y } => PathSegment::MoveTo {
                x: x * scale,
                y: y * scale,
            },
            PathSegment::LineTo { x, y } => PathSegment::LineTo {
                x: x * scale,
                y: y * scale,
            },
            PathSegment::QuadTo { cx, cy, x, y } => PathSegment::QuadTo {
                cx: cx * scale,
                cy: cy * scale,
                x: x * scale,
                y: y * scale,
            },
            PathSegment::CubicTo {
                cx1,
                cy1,
                cx2,
                cy2,
                x,
                y,
            } => PathSegment::CubicTo {
                cx1: cx1 * scale,
                cy1: cy1 * scale,
                cx2: cx2 * scale,
                cy2: cy2 * scale,
                x: x * scale,
                y: y * scale,
            },
            PathSegment::Close => PathSegment::Close,
        })
        .collect()
}

fn downsample_rgba_box(src: &[u8], src_w: usize, src_h: usize, factor: usize) -> Vec<u8> {
    let dst_w = src_w / factor;
    let dst_h = src_h / factor;
    let mut out = vec![0u8; dst_w * dst_h * 4];
    let samples = (factor * factor) as u32;

    for dy in 0..dst_h {
        for dx in 0..dst_w {
            let mut acc = [0u32; 4];
            let sx0 = dx * factor;
            let sy0 = dy * factor;
            for oy in 0..factor {
                for ox in 0..factor {
                    let sx = sx0 + ox;
                    let sy = sy0 + oy;
                    let si = (sy * src_w + sx) * 4;
                    acc[0] += src[si] as u32;
                    acc[1] += src[si + 1] as u32;
                    acc[2] += src[si + 2] as u32;
                    acc[3] += src[si + 3] as u32;
                }
            }
            let di = (dy * dst_w + dx) * 4;
            out[di] = (acc[0] / samples) as u8;
            out[di + 1] = (acc[1] / samples) as u8;
            out[di + 2] = (acc[2] / samples) as u8;
            out[di + 3] = (acc[3] / samples) as u8;
        }
    }
    out
}

fn alpha_blend_pixel(pixels: &mut [u8], idx: usize, src: [u8; 4], blend_mode: BlendMode) {
    let src_a = src[3] as f32 / 255.0;
    if src_a <= 0.0 {
        return;
    }
    let dst_a = pixels[idx + 3] as f32 / 255.0;
    let out_a = src_a + dst_a * (1.0 - src_a);

    if out_a <= 0.0 {
        pixels[idx] = 0;
        pixels[idx + 1] = 0;
        pixels[idx + 2] = 0;
        pixels[idx + 3] = 0;
        return;
    }

    for i in 0..3 {
        let s = src[i] as f32 / 255.0;
        let d = pixels[idx + i] as f32 / 255.0;

        let blended = match blend_mode {
            BlendMode::Normal => s,
            BlendMode::Multiply => s * d,
            BlendMode::Screen => 1.0 - (1.0 - s) * (1.0 - d),
            BlendMode::Overlay => {
                if d < 0.5 {
                    2.0 * s * d
                } else {
                    1.0 - 2.0 * (1.0 - s) * (1.0 - d)
                }
            }
            BlendMode::SoftLight => {
                if s <= 0.5 {
                    d - (1.0 - 2.0 * s) * d * (1.0 - d)
                } else {
                    let g = if d <= 0.25 {
                        ((16.0 * d - 12.0) * d + 4.0) * d
                    } else {
                        d.sqrt()
                    };
                    d + (2.0 * s - 1.0) * (g - d)
                }
            }
            BlendMode::ColorDodge => {
                if s >= 1.0 {
                    1.0
                } else {
                    (d / (1.0 - s)).min(1.0)
                }
            }
            BlendMode::ColorBurn => {
                if s <= 0.0 {
                    0.0
                } else {
                    1.0 - ((1.0 - d) / s).min(1.0)
                }
            }
        };

        let out_c = (blended * src_a + d * dst_a * (1.0 - src_a)) / out_a;
        pixels[idx + i] = (out_c * 255.0).round().clamp(0.0, 255.0) as u8;
    }
    pixels[idx + 3] = (out_a * 255.0).round().clamp(0.0, 255.0) as u8;
}

#[inline]
fn alpha_blend_pixel_coverage(
    pixels: &mut [u8],
    idx: usize,
    src: [u8; 4],
    coverage: f32,
    blend_mode: BlendMode,
) {
    let cov = coverage.clamp(0.0, 1.0);
    if cov <= 0.0 {
        return;
    }
    if cov >= 0.999 {
        alpha_blend_pixel(pixels, idx, src, blend_mode);
        return;
    }
    let mut scaled = src;
    scaled[3] = (src[3] as f32 * cov).round().clamp(0.0, 255.0) as u8;
    if scaled[3] == 0 {
        return;
    }
    alpha_blend_pixel(pixels, idx, scaled, blend_mode);
}

fn alpha_blend_layer(dst: &mut [u8], src: &[u8], layer_opacity: f32) {
    let alpha = layer_opacity.clamp(0.0, 1.0);
    // Preview rows and full renders share this compositor. Fully covered
    // paper and empty overlays need no floating-point color blending.
    for (out, pixel) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        if pixel[3] == 0 {
            continue;
        }
        if pixel[3] == 255 && alpha == 1.0 {
            out.copy_from_slice(pixel);
            continue;
        }
        let a = (pixel[3] as f32 * alpha).round() as u8;
        alpha_blend_pixel(out, 0, [pixel[0], pixel[1], pixel[2], a], BlendMode::Normal);
    }
}

/// Fast box blur approximation of Gaussian blur (3-pass).
fn box_blur_f32(data: &mut [f32], w: u32, h: u32, radius: f32) {
    let r = (radius.round() as usize).max(1);
    let mut tmp = vec![0.0f32; data.len()];

    for _ in 0..3 {
        // Horizontal pass
        for y in 0..h as usize {
            let mut sum = 0.0f32;
            let mut count = 0u32;
            for x in 0..r.min(w as usize) {
                sum += data[y * w as usize + x];
                count += 1;
            }
            for x in 0..w as usize {
                let add_x = x + r;
                if add_x < w as usize {
                    sum += data[y * w as usize + add_x];
                    count += 1;
                }
                let sub_x = x as isize - r as isize;
                if sub_x >= 0 {
                    sum -= data[y * w as usize + sub_x as usize];
                    count -= 1;
                }
                tmp[y * w as usize + x] = sum / count as f32;
            }
        }

        // Vertical pass
        for x in 0..w as usize {
            let mut sum = 0.0f32;
            let mut count = 0u32;
            for y in 0..r.min(h as usize) {
                sum += tmp[y * w as usize + x];
                count += 1;
            }
            for y in 0..h as usize {
                let add_y = y + r;
                if add_y < h as usize {
                    sum += tmp[add_y * w as usize + x];
                    count += 1;
                }
                let sub_y = y as isize - r as isize;
                if sub_y >= 0 {
                    sum -= tmp[sub_y as usize * w as usize + x];
                    count -= 1;
                }
                data[y * w as usize + x] = sum / count as f32;
            }
        }
    }
}

/// Bilinear sampling from an RGBA pixel buffer.  Returns [0,0,0,0] for
/// coordinates outside the image.
fn bilinear_sample(src: &[u8], w: usize, h: usize, x: f32, y: f32) -> [u8; 4] {
    let x0 = x.floor() as isize;
    let y0 = y.floor() as isize;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;

    let sample = |sx: isize, sy: isize| -> [f32; 4] {
        if sx < 0 || sy < 0 || sx >= w as isize || sy >= h as isize {
            return [0.0; 4];
        }
        let idx = (sy as usize * w + sx as usize) * 4;
        [
            src[idx] as f32,
            src[idx + 1] as f32,
            src[idx + 2] as f32,
            src[idx + 3] as f32,
        ]
    };

    let tl = sample(x0, y0);
    let tr = sample(x0 + 1, y0);
    let bl = sample(x0, y0 + 1);
    let br = sample(x0 + 1, y0 + 1);

    let mut out = [0u8; 4];
    for c in 0..4 {
        let v = tl[c] * (1.0 - fx) * (1.0 - fy)
            + tr[c] * fx * (1.0 - fy)
            + bl[c] * (1.0 - fx) * fy
            + br[c] * fx * fy;
        out[c] = v.round().clamp(0.0, 255.0) as u8;
    }
    out
}

fn rgba_to_rgb(rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgba.len() / 4 * 3);
    for i in (0..rgba.len()).step_by(4) {
        out.push(rgba[i]);
        out.push(rgba[i + 1]);
        out.push(rgba[i + 2]);
    }
    out
}

// ---------------------------------------------------------------------------
// Color parsing
// ---------------------------------------------------------------------------

fn parse_hex_rgb(hex: &str) -> anyhow::Result<[u8; 3]> {
    let v = hex.trim_start_matches('#');
    match v.len() {
        6 => {
            let r = u8::from_str_radix(&v[0..2], 16)?;
            let g = u8::from_str_radix(&v[2..4], 16)?;
            let b = u8::from_str_radix(&v[4..6], 16)?;
            Ok([r, g, b])
        }
        3 => {
            let r = u8::from_str_radix(&v[0..1].repeat(2), 16)?;
            let g = u8::from_str_radix(&v[1..2].repeat(2), 16)?;
            let b = u8::from_str_radix(&v[2..3].repeat(2), 16)?;
            Ok([r, g, b])
        }
        _ => Err(StorySeedError::InvalidColor(hex.to_string()).into()),
    }
}

fn parse_hex_rgba(hex: &str, opacity: f32) -> anyhow::Result<[u8; 4]> {
    let [r, g, b] = parse_hex_rgb(hex)?;
    let a = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    Ok([r, g, b, a])
}

// ---------------------------------------------------------------------------
// v0.10: path, image, clip, mask helpers
// ---------------------------------------------------------------------------

fn flatten_path_segments(segments: &[PathSegment]) -> Vec<(f32, f32)> {
    let mut pts: Vec<(f32, f32)> = Vec::new();
    let mut cx = 0.0f32;
    let mut cy = 0.0f32;
    for seg in segments {
        match seg {
            PathSegment::MoveTo { x, y } => {
                pts.push((*x, *y));
                cx = *x;
                cy = *y;
            }
            PathSegment::LineTo { x, y } => {
                pts.push((*x, *y));
                cx = *x;
                cy = *y;
            }
            PathSegment::QuadTo {
                cx: qcx,
                cy: qcy,
                x,
                y,
            } => {
                for i in 1..=8u32 {
                    let t = i as f32 / 8.0;
                    let it = 1.0 - t;
                    let px = it * it * cx + 2.0 * it * t * qcx + t * t * x;
                    let py = it * it * cy + 2.0 * it * t * qcy + t * t * y;
                    pts.push((px, py));
                }
                cx = *x;
                cy = *y;
            }
            PathSegment::CubicTo {
                cx1,
                cy1,
                cx2,
                cy2,
                x,
                y,
            } => {
                for i in 1..=12u32 {
                    let t = i as f32 / 12.0;
                    let it = 1.0 - t;
                    let px = it * it * it * cx
                        + 3.0 * it * it * t * cx1
                        + 3.0 * it * t * t * cx2
                        + t * t * t * x;
                    let py = it * it * it * cy
                        + 3.0 * it * it * t * cy1
                        + 3.0 * it * t * t * cy2
                        + t * t * t * y;
                    pts.push((px, py));
                }
                cx = *x;
                cy = *y;
            }
            PathSegment::Close => {
                if let Some(&(fx, fy)) = pts.first() {
                    pts.push((fx, fy));
                    cx = fx;
                    cy = fy;
                }
            }
        }
    }
    pts
}

fn point_in_polygon(px: f32, py: f32, poly: &[(f32, f32)]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if ((yi > py) != (yj > py)) && (px < (xj - xi) * (py - yi) / (yj - yi) + xi) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn ellipse_fill_coverage(px: f32, py: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> f32 {
    if rx <= 0.0 || ry <= 0.0 {
        return 0.0;
    }
    let dx = (px - cx) / rx;
    let dy = (py - cy) / ry;
    let d2 = dx * dx + dy * dy;
    if d2 <= 1.0 {
        1.0
    } else {
        0.0
    }
}

fn count_non_empty_pixels(pixels: &[u8]) -> usize {
    pixels.chunks(4).filter(|p| p[3] > 0).count()
}

fn compute_non_empty_bounds(pixels: &[u8], width: u32, height: u32) -> Option<[u32; 4]> {
    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let mut found = false;
    for (i, chunk) in pixels.chunks(4).enumerate() {
        if chunk[3] > 0 {
            let x = (i as u32) % width;
            let y = (i as u32) / width;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
            found = true;
        }
    }
    if found {
        Some([min_x, min_y, max_x, max_y])
    } else {
        None
    }
}

impl Canvas {
    fn draw_image(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        data: &str,
        opacity: f32,
    ) -> anyhow::Result<()> {
        let img = decode_raster_image(data)
            .ok_or_else(|| anyhow::anyhow!("failed to decode image data"))?;
        let cw = self.width;
        let ch = self.height;
        let layer = self.active_layer_mut()?;
        let pixels = &mut layer.pixels;

        let iw = img.width as f32;
        let ih = img.height as f32;
        let dst_x0 = x as i32;
        let dst_y0 = y as i32;
        let dst_x1 = (x + width) as i32;
        let dst_y1 = (y + height) as i32;

        for dy in dst_y0..dst_y1 {
            if dy < 0 || dy >= ch as i32 {
                continue;
            }
            for dx in dst_x0..dst_x1 {
                if dx < 0 || dx >= cw as i32 {
                    continue;
                }
                let tx = ((dx - dst_x0) as f32 / width * iw) as usize;
                let ty = ((dy - dst_y0) as f32 / height * ih) as usize;
                let tx = tx.min(img.width - 1);
                let ty = ty.min(img.height - 1);
                let si = (ty * img.width + tx) * 4;
                let src_r = img.rgba[si];
                let src_g = img.rgba[si + 1];
                let src_b = img.rgba[si + 2];
                let src_a = img.rgba[si + 3] as f32 / 255.0 * opacity;

                let di = (dy as u32 * cw + dx as u32) as usize * 4;
                let dst_a = pixels[di + 3] as f32 / 255.0;
                let out_a = src_a + dst_a * (1.0 - src_a);
                if out_a > 0.0 {
                    let inv_out_a = 1.0 / out_a;
                    pixels[di] = ((src_r as f32 * src_a
                        + pixels[di] as f32 * dst_a * (1.0 - src_a))
                        * inv_out_a) as u8;
                    pixels[di + 1] = ((src_g as f32 * src_a
                        + pixels[di + 1] as f32 * dst_a * (1.0 - src_a))
                        * inv_out_a) as u8;
                    pixels[di + 2] = ((src_b as f32 * src_a
                        + pixels[di + 2] as f32 * dst_a * (1.0 - src_a))
                        * inv_out_a) as u8;
                    pixels[di + 3] = (out_a * 255.0).round() as u8;
                }
            }
        }
        Ok(())
    }

    fn draw_path_stroke(&mut self, segments: &[PathSegment], brush: &Brush) -> anyhow::Result<()> {
        let pts_2d = flatten_path_segments(segments);
        if pts_2d.is_empty() {
            return Ok(());
        }
        let points: Vec<Point> = pts_2d
            .iter()
            .map(|&(x, y)| Point {
                x,
                y,
                pressure: 1.0,
                opacity: None,
            })
            .collect();
        self.draw_stroke(&points, brush)
    }

    fn draw_path_shape(
        &mut self,
        segments: &[PathSegment],
        fill: Option<&str>,
        stroke: Option<&str>,
        stroke_width: f32,
        opacity: f32,
    ) -> anyhow::Result<()> {
        let pts_2d = flatten_path_segments(segments);
        if let Some(fill_color) = fill {
            let [fr, fg, fb] = parse_hex_rgb(fill_color)?;
            let fa = (opacity * 255.0).round() as u8;
            let cw = self.width;
            let ch = self.height;

            let min_x = pts_2d.iter().map(|p| p.0).fold(f32::MAX, f32::min) as i32;
            let max_x = pts_2d.iter().map(|p| p.0).fold(f32::MIN, f32::max).ceil() as i32;
            let min_y = pts_2d.iter().map(|p| p.1).fold(f32::MAX, f32::min) as i32;
            let max_y = pts_2d.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as i32;

            let layer = self.active_layer_mut()?;
            for py in min_y.max(0)..=max_y.min(ch as i32 - 1) {
                for px in min_x.max(0)..=max_x.min(cw as i32 - 1) {
                    if point_in_polygon(px as f32 + 0.5, py as f32 + 0.5, &pts_2d) {
                        let idx = (py as u32 * cw + px as u32) as usize * 4;
                        alpha_blend_pixel(
                            &mut layer.pixels,
                            idx,
                            [fr, fg, fb, fa],
                            BlendMode::Normal,
                        );
                    }
                }
            }
        }

        if let Some(stroke_color) = stroke {
            let points: Vec<Point> = pts_2d
                .iter()
                .map(|&(x, y)| Point {
                    x,
                    y,
                    pressure: 1.0,
                    opacity: None,
                })
                .collect();
            let mut b = Brush {
                r#type: BrushType::Round,
                size: stroke_width,
                hardness: 0.9,
                opacity,
                color: stroke_color.to_string(),
                spacing: 0.1,
                flow: 1.0,
                blend_mode: BlendMode::Normal,
                angle: 0.0,
                size_jitter: 0.0,
                opacity_jitter: 0.0,
                texture: BrushTexture::None,
                color_end: None,
                size_end: None,
                wetness: 0.0,
                tip_image: None,
                angle_follow_stroke: false,
                position_jitter: 0.0,
            };
            b.size = stroke_width;
            self.draw_stroke(&points, &b)?;
        }
        Ok(())
    }

    fn apply_active_layer_mask<F>(&mut self, mask_fn: F) -> anyhow::Result<()>
    where
        F: Fn(usize) -> f32,
    {
        let layer = self.active_layer_mut()?;
        let n = layer.pixels.len() / 4;
        for i in 0..n {
            let idx = i * 4;
            let cur_a = layer.pixels[idx + 3] as f32 / 255.0;
            let mask_a = mask_fn(i);
            layer.pixels[idx + 3] = (cur_a * mask_a * 255.0).round() as u8;
            if layer.pixels[idx + 3] == 0 {
                layer.pixels[idx] = 0;
                layer.pixels[idx + 1] = 0;
                layer.pixels[idx + 2] = 0;
            }
        }
        Ok(())
    }

    fn clip_rect(&mut self, x: f32, y: f32, width: f32, height: f32, radius: f32) {
        let cw = self.width;
        let ch = self.height;
        if let Ok(layer) = self.active_layer_mut() {
            let pixels = &mut layer.pixels;
            let n = (cw * ch) as usize;
            for i in 0..n {
                let px = (i as u32 % cw) as f32 + 0.5;
                let py = (i as u32 / cw) as f32 + 0.5;
                let inside = if radius <= 0.0 {
                    px >= x && px <= x + width && py >= y && py <= y + height
                } else {
                    let ix = px.max(x + radius).min(x + width - radius);
                    let iy = py.max(y + radius).min(y + height - radius);
                    let dx = px - ix;
                    let dy = py - iy;
                    dx * dx + dy * dy <= radius * radius
                };
                if !inside {
                    let idx = i * 4;
                    pixels[idx] = 0;
                    pixels[idx + 1] = 0;
                    pixels[idx + 2] = 0;
                    pixels[idx + 3] = 0;
                }
            }
        }
    }

    fn clip_ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32) {
        let cw = self.width;
        let ch = self.height;
        if let Ok(layer) = self.active_layer_mut() {
            let pixels = &mut layer.pixels;
            let n = (cw * ch) as usize;
            for i in 0..n {
                let px = (i as u32 % cw) as f32 + 0.5;
                let py = (i as u32 / cw) as f32 + 0.5;
                let coverage = ellipse_fill_coverage(px, py, cx, cy, rx, ry);
                if coverage == 0.0 {
                    let idx = i * 4;
                    pixels[idx] = 0;
                    pixels[idx + 1] = 0;
                    pixels[idx + 2] = 0;
                    pixels[idx + 3] = 0;
                }
            }
        }
    }

    fn clip_path(&mut self, vertices: &[Point]) {
        let cw = self.width;
        let ch = self.height;
        let poly: Vec<(f32, f32)> = vertices.iter().map(|p| (p.x, p.y)).collect();
        if let Ok(layer) = self.active_layer_mut() {
            let pixels = &mut layer.pixels;
            let n = (cw * ch) as usize;
            for i in 0..n {
                let px = (i as u32 % cw) as f32 + 0.5;
                let py = (i as u32 / cw) as f32 + 0.5;
                if !point_in_polygon(px, py, &poly) {
                    let idx = i * 4;
                    pixels[idx] = 0;
                    pixels[idx + 1] = 0;
                    pixels[idx + 2] = 0;
                    pixels[idx + 3] = 0;
                }
            }
        }
    }

    fn mask_with_image(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        data: &str,
        invert: bool,
    ) -> anyhow::Result<()> {
        let img = decode_raster_image(data)
            .ok_or_else(|| anyhow::anyhow!("failed to decode mask image"))?;
        let cw = self.width;
        self.apply_active_layer_mask(|i| {
            let px = (i as u32 % cw) as f32 + 0.5;
            let py = (i as u32 / cw) as f32 + 0.5;
            if px < x || px > x + width || py < y || py > y + height {
                return if invert { 1.0 } else { 0.0 };
            }
            let tx = ((px - x) / width * img.width as f32) as usize;
            let ty = ((py - y) / height * img.height as f32) as usize;
            let tx = tx.min(img.width - 1);
            let ty = ty.min(img.height - 1);
            let si = (ty * img.width + tx) * 4;
            let a = img.rgba[si + 3] as f32 / 255.0;
            if invert {
                1.0 - a
            } else {
                a
            }
        })
    }

    fn mask_with_layer(&mut self, layer_name: &str, invert: bool) -> anyhow::Result<()> {
        let mask_pixels = self
            .layers
            .iter()
            .find(|l| l.name == layer_name)
            .ok_or_else(|| StorySeedError::LayerNotFound(layer_name.to_string()))?
            .pixels
            .clone();
        self.apply_active_layer_mask(|i| {
            let a = mask_pixels[i * 4 + 3] as f32 / 255.0;
            if invert {
                1.0 - a
            } else {
                a
            }
        })
    }
}
