# StorySeed

The Python package and command are both `storyseed`. Projects are saved as `project.storyseed`.

**The drawing engine built for AI.** StorySeed lets your AI assistant create, edit, and export images — right from the chat.


## Install

```bash
python -m pip install --upgrade storyseed
```

**Supported platforms:** Windows (x64), macOS (Apple Silicon), Linux (x64, glibc 2.39+).

## Quick start

1. Install StorySeed:

```bash
python -m pip install --upgrade storyseed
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
- **Assets** — import images once, reuse across compositions
- **Export** — PNG, JPEG, WebP with optional supersampling

StorySeed is free and open source. Create multiple canvases without a fixed count limit, reuse imported assets and export up to 8K. PNG, JPEG and WebP support 1x (default), 2x and 4x sampling within memory and pixel limits.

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

## License

MIT
