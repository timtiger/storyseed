# StorySeed Installable MCP Plan

## Goal

Make StorySeed installable as a local MCP command so users can configure:

```json
{
  "mcpServers": {
    "omnidraw": {
      "command": "omnidraw"
    }
  }
}
```

instead of hardcoding a repo-local Rust binary path.

## Phase 1

Current implementation is intentionally minimal and Windows-first:

- keep Rust as the real MCP server
- add a Python launcher package at `packages/omnidraw-python`
- `pip install ./packages/omnidraw-python` bundles a prebuilt Rust binary into the installed package
- installed console script `omnidraw` launches the bundled binary

## Packaging Flow

1. Build `crates/omnidraw-mcp` into `zzbuild-live/release/omnidraw.exe`
2. Run `pip install ./packages/omnidraw-python` from the repo root
3. `setup.py` copies the built binary into `omnidraw_launcher/bin/`
4. `pip` exposes the `omnidraw` console command
5. MCP clients point at `command: "omnidraw"`

Current repo helper:

- `scripts/reinstall-omnidraw-local.ps1`: build Rust release + force-reinstall the Python package for the common local dev loop
- `scripts/build-omnidraw-python-dist.ps1`: build Rust release + produce Python `sdist` / wheel artifacts

## Environment Variables

### Build time

- `OMNIDRAW_PACKAGE_BINARY`: explicit binary path to bundle during package build

### Runtime

- `OMNIDRAW_BIN`: explicit runtime binary path override
- `OMNIDRAW_LICENSE_KEY`
- `OMNIDRAW_LICENSE_PROVIDER`
- `OMNIDRAW_PRODUCT_SLUG`
- `OMNIDRAW_OFFLINE_KEY`

### Diagnostics

- `omnidraw --print-binary-path`
- `omnidraw --launcher-diagnostics`

## Why Python First

- easiest path to a user-installable local command
- keeps the Rust MCP server unchanged
- compatible with future PyPI distribution
- can later evolve into multi-platform wheels with CI-built binaries

## Next Phase

- add macOS/Linux binary packaging
- move from local `pip install ./packages/omnidraw-python` to publishable wheels
- add CI matrix builds
- add website install docs and downloadable releases
- serve install and pricing content from `apps/website`
