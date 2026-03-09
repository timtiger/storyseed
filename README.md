# OmniDraw

AI drawing engine — a headless tool that gives AI a paintbrush to create any type of artwork: sketches, oil paintings, ink wash, and anything a human artist could draw on paper.

## Architecture

```
AI (Claude/GPT/etc.)
  ↓ MCP protocol (stdio)
omnidraw-mcp (MCP server binary)
  ↓
omnidraw-core (pure Rust library)
  ↓
pixel rendering → PNG/JPEG/WebP export
```

- `omnidraw-core`: document/layer model, brush engine, pixel rendering, image export
- `omnidraw-mcp`: MCP server exposing 8 tools via stdio

## MCP Tools

| Tool | Description |
|------|-------------|
| `create_canvas` | Create a new drawing canvas |
| `draw` | Execute drawing commands (stroke, fill, erase, layers) |
| `get_canvas` | Get current canvas state and image |
| `undo` | Undo last operation(s) |
| `redo` | Redo undone operation(s) |
| `export` | Export canvas as PNG/JPEG/WebP |
| `list_canvases` | List all open canvases |
| `close_canvas` | Close a canvas and free memory |

## Draw Commands

| Command | Purpose |
|---------|---------|
| `layer_create` | Create a new layer |
| `layer_select` | Switch active layer |
| `layer_set_opacity` | Set layer opacity |
| `layer_set_visible` | Show/hide layer |
| `stroke` | Draw a brush stroke |
| `fill` | Fill active layer with color |
| `erase` | Erase along a path |
| `scatter` | Scatter dabs in a region |
| `fill_path` | Fill an arbitrary polygon |
| `bezier` | Draw a bezier-guided stroke |
| `smudge` | Smudge existing paint |
| `text` | Render text |
| `text_box` | Wrapped/aligned text layout |
| `rect` | Rounded rectangle |
| `ellipse` | Ellipse or circle |
| `line` | Straight line |
| `arrow` | Arrow line |
| `polygon` | Regular polygon |
| `gradient` | Linear or radial gradient |
| `shadow` | Drop shadow |
| `blur` | Blur active layer |
| `translate` | Move active layer |
| `rotate` | Rotate active layer |
| `scale` | Scale active layer |
| `flip` | Flip active layer |
| `clear_layer` | Clear active layer |

## Brush Parameters

```json
{
  "type": "round",
  "size": 8,
  "hardness": 0.5,
  "opacity": 0.9,
  "color": "#333333",
  "spacing": 0.25,
  "flow": 0.8,
  "blend_mode": "normal"
}
```

- `type`: round, flat, fan, texture
- `size`: brush diameter in pixels (1-500)
- `hardness`: edge hardness, 0.0 (soft) to 1.0 (hard)
- `opacity`: overall stroke opacity (0.0-1.0)
- `color`: hex color (#RGB or #RRGGBB)
- `spacing`: stamp spacing relative to brush size (0.01-2.0)
- `flow`: ink flow per stamp (0.0-1.0)
- `blend_mode`: normal, multiply, screen, overlay, soft_light, color_dodge, color_burn
- `tip_image`: base64 PNG custom tip
- `angle_follow_stroke`: angle follows path direction
- `position_jitter`: perpendicular stamp jitter
- `wetness`: blend toward existing paint

## Points Format

Compact arrays to save tokens:
- `[x, y]` — default pressure 1.0
- `[x, y, pressure]` — with pressure (0.0-1.0)
- `[x, y, pressure, opacity]` — with per-point opacity override

## Example Usage (MCP)

```json
// 1. Create canvas
{ "tool": "create_canvas", "arguments": { "width": 2048, "height": 2048, "background": "#FFFFFF" } }

// 2. Draw
{ "tool": "draw", "arguments": {
    "canvas_id": "abc123",
    "commands": [
      { "type": "layer_create", "name": "sketch" },
      { "type": "stroke",
        "points": [[100,100], [150,120,0.8], [200,180,0.6]],
        "brush": { "size": 5, "hardness": 0.3, "opacity": 0.9, "color": "#333", "spacing": 0.15 }
      }
    ]
  }
}

// 3. Export
{ "tool": "export", "arguments": { "canvas_id": "abc123", "format": "png" } }
```

## Build (no admin required)

Toolchain: `x86_64-pc-windows-gnullvm`

```powershell
& "$env:USERPROFILE\.cargo\bin\cargo.exe" build -p omnidraw-mcp
```

Binary output: `omnidraw/zzbuild/debug/omnidraw.exe`

## MCP Configuration

Add to your MCP client config (e.g. Cursor `mcp.json`):

```json
{
  "mcpServers": {
    "omnidraw": {
      "command": "C:\\path\\to\\omnidraw.exe"
    }
  }
}
```
