# StorySeed 0.1.0 Static Release

## Goal

Ship the first usable static-image version of StorySeed as an MCP-only drawing engine.

This release is not trying to solve animation, timeline editing, or scene-object semantics. It is the baseline that proves an AI agent can create projects, manage multiple static compositions, inspect scene state, save/reload, and export static scenes through MCP with deterministic results.

## In Scope

- MCP-only workflow via `storyseed-mcp`
- Project-aware workflow:
  - one `project.storyseed` source file per project
  - `assets/` for imported source assets
  - `exports/` for rendered outputs
  - multiple compositions per project
- Scene/document as the source of truth for:
  - preview
  - undo/redo
  - save/load
  - export
- Painterly brush authoring
- Shapes and rich path primitives
- Text rendering, including Simplified Chinese fallback
- Embedded raster image import
- Destructive clip and mask compositing
- AI-facing inspection via `inspect_canvas`
- Deterministic regression coverage for validated static scenarios

## Out Of Scope

- Animation timeline
- Rigging / scene graph object model
- Video export
- Retained non-destructive compositing stack
- GUI editor
- Networked server mode

## Release Surface

### Tools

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
- `get_canvas`
- `inspect_canvas`
- `undo`
- `redo`
- `export`
- `export_composition`

### Authoring primitives

- Layers: create/select/opacity/visibility/clear
- Paint: `stroke`, `fill`, `erase`, `scatter`, `fill_path`, `bezier`, `smudge`
- Shape and path: `rect`, `ellipse`, `line`, `arrow`, `polygon`, `path_stroke`, `path_shape`
- Text: `text`, `text_box`
- Image: `image`
- Effects: `diffuse`, `set_paper_grain`, `gradient`, `shadow`, `blur`
- Compositing: `clip_rect`, `clip_ellipse`, `clip_path`, `mask_image`, `mask_layer`
- Transform: `translate`, `rotate`, `scale`, `flip`

## Acceptance Criteria

The release is considered acceptable when all of the following are true:

1. An AI can create or open a project, create multiple compositions inside it, and persist them to one `project.storyseed`.
2. An AI can produce a static composition end-to-end through MCP only.
3. A single scene can combine image import, path authoring, clip/mask operations, and Chinese text.
4. `inspect_canvas` returns useful structural state for self-checking:
   - active layer
   - command count
   - per-layer visibility
   - non-empty pixel count
   - non-empty bounds
5. `save_project` followed by `open_project` preserves project structure and rendered results.
6. Exported output is stable under validated replay scenarios.
7. Public real-world PNG assets can be imported successfully.

## Validated Scenarios

### Project roundtrip with multiple compositions

Validated in unit tests with:

- one project
- two compositions
- one imported PNG asset
- drawing via `asset_id`
- `save_project`
- `open_project`

Observed result:

- composition list is preserved
- asset registry is preserved
- drawn command history survives reopen

### Static foundation composite

Validated through MCP with:

- image import
- `mask_image`
- `mask_layer`
- `clip_rect`
- `clip_path`
- `path_shape`
- `path_stroke`
- Chinese text
- `inspect_canvas`
- save/open/export replay

Observed result:

- scene produced successfully
- layer structure inspectable
- reloaded PNG hash matched original export

### Real online PNG import

Validated against public GitHub-hosted PNG assets:

- `rust.png`
- `react.png`

Observed result:

- online PNG import works
- transparency is preserved
- image + `clip_ellipse` works
- one failure case during testing was traced to long MCP base64 parameter handling noise rather than core image decode/render logic

## Known Constraints

- `image` still supports direct base64 payloads, but the preferred ergonomic path is `import_asset` + `asset_id`.
- Internally, composition snapshots remain self-contained when written into `project.storyseed`, so imported raster assets are currently duplicated between `assets/` and saved scene payloads.
- `clip_*` and `mask_*` are destructive operations on the active layer alpha, not a retained compositing stack.
- This version is optimized for static scenes, not future animation semantics.

## Recommended 0.1.0 Positioning

Describe `0.1.0` as:

> A first usable MCP-native static drawing engine for AI agents, with project-aware source management, deterministic document replay, painterly brushes, vector/path support, image compositing, and Chinese text rendering.

## Next After 0.1.0

- Curated demo scenes / presets for common output types
- Deduplicated asset references inside saved project snapshots
- More formal sample project bundle
- Research branch for object/animation architecture, intentionally separate from static release scope
