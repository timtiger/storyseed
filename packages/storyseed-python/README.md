# StorySeed

The Python package and command are both `storyseed`. Projects are saved as `project.storyseed`.

**The drawing engine built for AI.** StorySeed lets your AI assistant create, edit, and export images — right from the chat.


## Install

Replace the example path with the actual filename of your platform wheel.

```bash
python -m pip install ./path/to/storyseed.whl
```

**Supported platforms:** Windows (x64), macOS (Apple Silicon), Linux (x64).

## Quick start

1. Install StorySeed:

```bash
python -m pip install ./path/to/storyseed.whl
```

2. Add to your MCP client config (Cursor, Claude Desktop, etc.):

```json
{
  "mcpServers": {
    "storyseed": {
      "command": "storyseed"
    }
  }
}
```

3. Reload your MCP client — done! Ask your AI to draw something.

## What it does

StorySeed is an MCP (Model Context Protocol) server that gives AI assistants a full drawing toolkit:

- **Shapes & text** — rectangles, ellipses, lines, arrows, polygons, text boxes
- **Brush engine** — strokes, fills, erasing, scatter, smudge, wet brush mixing
- **Effects** — gradients, shadows, blur, clipping masks, ink diffusion, paper grain
- **Layers** — create, select, set opacity, toggle visibility
- **Projects** — save/load `.storyseed` project files with full undo history
- **Assets** — import images once, reuse across compositions (Pro)
- **Export** — PNG, JPEG, WebP with optional supersampling (Pro)

The free edition supports two compositions per project, local save and reopen, and export up to 8K.

## How it works

This Python package is a thin launcher that bundles a prebuilt Rust binary. When you run `storyseed`, it starts the Rust MCP server which communicates with your AI client over stdio.

### Diagnostics

```bash
storyseed --print-binary-path
storyseed --launcher-diagnostics
```

### Environment variables

| Variable | Description |
|----------|-------------|
| `STORYSEED_BIN` | Override the bundled binary path at runtime |
| `STORYSEED_LICENSE_KEY` | Optional license key |

## License

MIT
