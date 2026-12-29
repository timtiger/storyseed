# StorySeed

**Give your AI a canvas.** Draw, revise and animate with an MCP assistant. StorySeed renders locally and saves an editable project alongside your PNG or MP4.

[Live demos](https://timtiger.github.io/storyseed/) · [简体中文](README.zh-CN.md) · [Gallery & recipes](docs/showcase/README.md) · [Feedback](#feedback)

## Quick start

StorySeed runs as a local MCP server for your AI assistant. **Both installation options include the prebuilt engine. No Git checkout or Rust compiler required.** Choose one.

Supported platforms · Windows x64, Linux x64 (glibc 2.39+) and Apple Silicon (macOS 11+).

### Option 1 · Automatic download with npm (recommended)

Install [Node.js LTS](https://nodejs.org/en/download) (minimum 18). In clients that use `mcpServers`, merge the `storyseed` entry below into your existing MCP configuration. Reload the client. On first launch npx downloads [StorySeed from npm](https://www.npmjs.com/package/storyseed).

```json
{
  "mcpServers": {
    "storyseed": { "command": "npx", "args": ["-y", "storyseed"] }
  }
}
```

### Option 2 · Install from [PyPI](https://pypi.org/project/storyseed/#files)

Run this in your terminal.

```sh
python -m pip install --upgrade storyseed
```

Replace the value of the `storyseed` entry above with `{"command": "storyseed"}` and reload the client. Use the full path to the executable if your client cannot find it.

### Draw your first comic

Check that your assistant can see StorySeed’s `create_project` tool. Then try this in a writable workspace.

> Use StorySeed to create a new project named Sunrise. Make a two-panel comic with the comic starter. Use “Sunrise tomorrow?” on the left and “Only if the cat comes.” on the right. Show me the preview, save the project and export sunrise.png.

Try a revision using the same starter with a new right caption. [See the exact fields and 24 starters](docs/starters.md). For a video, start with the [six-shot script](docs/examples/summit.json) and [animation and voice guide](docs/video.md).

Rendering runs on your computer. Your AI client may use a cloud model. Silent MP4 export works without Python. New local speech requires separate models. [Build from source](#build) or [package a local build](#local-installable-mcp).

## Feedback

Trouble installing, finding the tools, or using the result? [Open a GitHub issue](https://github.com/timtiger/storyseed/issues/new/choose) or comment on the StorySeed post that brought you here. One sentence helps. For example, “I exported a comic for my slides and the second speech bubble was cut off.” Include your OS and MCP client if you know them.

You can ask your assistant for a draft.

> Summarize my StorySeed task, expected result and actual outcome in one sentence for my review. Do not send it. Omit artwork, chat history, personal details, paths, secrets, Studio URLs and full logs.

Review before posting. Issues and public comments are visible to others.

## Gallery

<p align="center">
  <img src="docs/showcase/meadow.gif" width="400" alt="Grass, stems and petals build up into three wildflowers on cream paper">
</p>

**Wildflowers** · 35 drawing instructions, 251 strokes. The animation shows one instruction per frame, including repeated petals and blades of grass. [Replay the recipe](docs/showcase/README.md#meadow) or [download the MP4](docs/showcase/meadow.mp4).

| [Watercolor poppies](docs/examples/poppies.json) | [Two-panel comic](docs/starters.md) | [Graphite raven](docs/examples/graphite-stump-raven.json) |
|:---:|:---:|:---:|
| ![Watercolor poppies](docs/examples/poppies-watercolor.png) | ![Two-panel comic](docs/examples/starters/comic.png) | ![Graphite raven](docs/examples/graphite-stump-raven.png) |

## For developers

Projects are saved as `project.storyseed`. Explore [canvas sizes up to 8K](docs/draw-curves.md#多分辨率绘制), [graphite studies](docs/graphite-plan.md) and [project progress](docs/PROGRESS.md).

## Architecture

```text
AI (Cursor / Claude / GPT / agent)
  ↓ MCP stdio
storyseed-mcp
  ↓
storyseed-core
  ↓
scene/document replay → layer compositing → PNG/JPEG/WebP export
```

- `storyseed-core`: scene/document model, layer system, brush engine, vector/path rendering, image import, mask/clip, text rendering, pixel export
- `storyseed-mcp`: MCP server binary exposing project/composition/asset tools via stdio
- Animation and editing use the same projects. Silent MP4 export uses built-in OpenH264. The Python and npm launchers install FFmpeg for mixing and conversion. Speech models are optional.

## Repository Layout

StorySeed is evolving toward a single monorepo with separate layers for engine/runtime, install adapters, and future apps.

Current source layout:

- `crates/storyseed-core`: Rust drawing engine
- `crates/storyseed-mcp`: Rust MCP runtime
- `packages/storyseed-python`: Python launcher package for local installable MCP packaging
- `apps/website`: placeholder for the future website app
- `docs/`: release, install, and repository design docs

Planned long-term layout:

- `crates/`: Rust source of truth
- `packages/`: distribution adapters such as the Python launcher package
- `apps/website`: future web app for landing page, pricing, install docs, and payment entry

See `docs/monorepo-layout.md` for the repository boundary rules.

## What Is Shipped

### MCP tools

StorySeed currently exposes 24 MCP tools including `help`. Start with
[`draw_scene` for coordinate-free layout](docs/draw-scene.md),
[`draw_figure` for people, pets and custom skeletons](docs/draw-figure.md),
[`draw_curves` for freehand painting, watercolor and directional lighting](docs/draw-curves.md), or `draw` for individual commands.

- `create_project`
- `open_project`
- `get_project_info`
- `save_project`
- `create_composition`
- `list_compositions`
- `get_composition_info`
- `rename_composition`
- `delete_composition`
- `import_asset`
- `list_assets`
- `get_asset_info`
- `draw`
- `draw_scene`
- [`draw_figure`](docs/draw-figure.md)
- [`draw_curves`](docs/draw-curves.md)
- [`review_drawing` for measuring and correcting selected strokes](docs/review-drawing.md)
- `get_canvas`
- `inspect_canvas`
- `undo`
- `redo`
- `export`
- `export_composition`
- `help`

### Authoring coverage

- Layers: create/select/set opacity/set visibility/clear
- Freeform paint: `stroke`, `fill`, `erase`, `scatter`, `fill_path`, `bezier`, `smudge`
- Paths and shapes: `path_stroke`, `path_shape`, `rect`, `ellipse`, `line`, `arrow`, `polygon`
- Text: `text`, `text_box`
- Image: `image`
- Effects: `diffuse`, `set_paper_grain`, `gradient`, `shadow`, `blur`
- Compositing: `clip_rect`, `clip_ellipse`, `clip_path`, `mask_image`, `mask_layer`
- Transform: `translate`, `rotate`, `scale`, `flip`

## Project Model

StorySeed is now project-aware. One project can contain multiple editable compositions.

```text
<parent-dir>/
  <project-name>/
    project.storyseed
    assets/
    exports/
```

- `project.storyseed`: the saved source of truth for the whole project
- `assets/`: imported external assets copied into the project
- `exports/`: rendered PNG/JPEG/WebP outputs
- `composition_id`: stable ID for one screen/artboard/keyframe-sized drawing surface
- `asset_id`: stable ID returned by `import_asset`

Recommended workflow:

1. `create_project` or `open_project`
2. `create_composition`
3. `import_asset` if you want reusable images
4. `draw`
5. `save_project`
6. `export_composition`

## Static Foundation Status

The current `v0.10` / `0.1.0` static baseline has been validated for:

- Scene-state unification across preview, undo/redo, save/load, and supersampling export
- Project-aware save/load with multiple compositions in a single `project.storyseed`
- Imported asset management via `asset_id` and project-local `assets/`
- Embedded raster image import
- Destructive clip and mask operations
- Rich path abstraction (`move_to`, `line_to`, `quad_to`, `cubic_to`, `close`)
- Chinese text rendering via embedded `Noto Sans SC`
- AI-facing structural inspection via `inspect_canvas`
- Deterministic save/load replay for validated scenarios

Real online PNG import has also been verified against public GitHub-hosted PNG assets.

## Brush System

Brush fields:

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

- Types: `round`, `flat`, `fan`, `texture`
- Textures: `none`, `pencil`, `charcoal`, `chalk`, `spray`, `bristle`
- Blend modes: `normal`, `multiply`, `screen`, `overlay`, `soft_light`, `color_dodge`, `color_burn`
- Supported controls: `angle`, `size_jitter`, `opacity_jitter`, `color_end`, `size_end`, `wetness`, `tip_image`, `angle_follow_stroke`, `position_jitter`

Compact point formats:

- `[x, y]`
- `[x, y, pressure]`
- `[x, y, pressure, opacity]`

## Text Support

- Embedded Inter Regular/Bold
- Embedded `Noto Sans SC` fallback for Simplified Chinese
- Deterministic offline rendering with no system font dependency
- `text_box` supports wrapping, alignment, and custom line height

## Example MCP Usage

```json
{
  "tool": "create_project",
  "arguments": {
    "project_name": "landing-demo",
    "parent_dir": "C:/Users/me/Documents/StorySeedProjects"
  }
}
```

```json
{
  "tool": "create_composition",
  "arguments": {
    "name": "Hero Screen",
    "width": 1600,
    "height": 900,
    "background": "#F6F4EF",
    "kind": "ui_screen"
  }
}
```

```json
{
  "tool": "import_asset",
  "arguments": {
    "path": "C:/Users/me/Downloads/logo.png"
  }
}
```

```json
{
  "tool": "draw",
  "arguments": {
    "composition_id": "cmp_001",
    "commands": [
      { "type": "layer_create", "name": "art", "opacity": 1.0 },
      {
        "type": "image",
        "asset_id": "ast_001",
        "x": 120,
        "y": 120,
        "width": 220,
        "height": 220,
        "opacity": 1.0
      },
      {
        "type": "text",
        "x": 120,
        "y": 420,
        "text": "静态生产基础",
        "font_size": 42,
        "color": "#1F2937",
        "font_weight": "bold",
        "opacity": 1.0
      }
    ]
  }
}
```

```json
{
  "tool": "export_composition",
  "arguments": {
    "composition_id": "cmp_001",
    "filename": "hero-screen.png"
  }
}
```

## Build

Toolchain: `x86_64-pc-windows-gnullvm`

```powershell
& "$env:USERPROFILE\.cargo\bin\cargo.exe" build -p storyseed-mcp --release
```

Binary output:

- `storyseed/zzbuild/release/storyseed.exe`

## Local Installable MCP

**For contributors building a custom Python package.** For the published version, follow the [quick start](#quick-start).

StorySeed now ships a minimal Python launcher package so the MCP server can be installed with `pip` instead of pointing Cursor directly at a repo-local Rust binary.

Current status:

- local packaging flow is implemented
- current documented path is Windows-first
- the Python package bundles an already-built `storyseed` Rust binary
- runtime override is supported with `STORYSEED_BIN`

### 1. Build the Rust MCP binary

Recommended local build path:

```powershell
$env:CARGO_TARGET_DIR="zzbuild-live"
& "$env:USERPROFILE\.cargo\bin\cargo.exe" build -p storyseed-mcp --release
```

Expected binary:

- `storyseed/zzbuild-live/release/storyseed.exe`

You can also override the packaged binary path during `pip install` with `STORYSEED_PACKAGE_BINARY`.

### 2. Install the launcher package

From the repository root:

```powershell
pip install ./packages/storyseed-python
```

For the usual local dev loop, you can also run:

```powershell
.\scripts\reinstall-storyseed-local.ps1
```

To build distributable Python package artifacts instead of reinstalling locally:

```powershell
.\scripts\build-storyseed-python-dist.ps1
```

What happens during install:

- `setup.py` looks for a built StorySeed binary in `zzbuild-live/release/`, `zzbuild-live2/release/`, `zzbuild/release/`, or `target/release/`
- the discovered binary is copied into the installed Python package
- `pip` exposes a console command named `storyseed`
- the launcher package lives in `packages/storyseed-python`

### 3. Point your MCP client at the installed command

Once installed, the MCP command becomes simply:

```json
{
  "mcpServers": {
    "storyseed": {
      "command": "storyseed",
      "args": []
    }
  }
}
```

### Optional environment variables

- `STORYSEED_BIN`: override the packaged runtime binary path
- `STORYSEED_PACKAGE_BINARY`: override which binary gets bundled during `pip install`

### Launcher diagnostics

After reinstalling, these commands help confirm which Rust binary the Python launcher is using:

```powershell
storyseed --print-binary-path
storyseed --launcher-diagnostics
```

## Cursor MCP Configuration

```json
{
  "mcpServers": {
    "storyseed": {
      "command": "storyseed",
      "args": []
    }
  }
}
```

## Release Notes

For the `0.1.0` static release scope and acceptance criteria, see `docs/release-0.1.0-static.md`.

For install/distribution notes, see `docs/installable-mcp-plan.md`.

For long-term repository structure, see `docs/monorepo-layout.md`.

For Python package release steps, see `docs/python-package-release.md`.
