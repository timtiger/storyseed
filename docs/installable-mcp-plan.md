# StorySeed Installable MCP Plan

## Goal

Make StorySeed installable as a local MCP command so users can configure:

```json
{
  "mcpServers": {
    "storyseed": {
      "command": "storyseed"
    }
  }
}
```

instead of hardcoding a repo-local Rust binary path.

## Phase 1

Current implementation is intentionally minimal and Windows-first:

- keep Rust as the real MCP server
- add a Python launcher package at `packages/storyseed-python`
- `pip install ./packages/storyseed-python` bundles a prebuilt Rust binary into the installed package
- installed console script `storyseed` launches the bundled binary

## Packaging Flow

1. Build `crates/storyseed-mcp` into `zzbuild-live/release/storyseed.exe`
2. Run `pip install ./packages/storyseed-python` from the repo root
3. `setup.py` copies the built binary into `storyseed_launcher/bin/`
4. `pip` exposes the `storyseed` console command
5. MCP clients point at `command: "storyseed"`

Current repo helper:

- `scripts/reinstall-storyseed-local.ps1`: build Rust release + force-reinstall the Python package for the common local dev loop
- `scripts/build-storyseed-python-dist.ps1`: build Rust release + produce Python `sdist` / wheel artifacts

## Environment Variables

### Build time

- `STORYSEED_PACKAGE_BINARY`: explicit binary path to bundle during package build

### Runtime

- `STORYSEED_BIN`: explicit runtime binary path override
- `STORYSEED_LICENSE_KEY`
- `STORYSEED_LICENSE_PROVIDER`
- `STORYSEED_PRODUCT_SLUG`
- `STORYSEED_OFFLINE_KEY`

### Diagnostics

- `storyseed --print-binary-path`
- `storyseed --launcher-diagnostics`

## Why Python First

- easiest path to a user-installable local command
- keeps the Rust MCP server unchanged
- compatible with future PyPI distribution
- can later evolve into multi-platform wheels with CI-built binaries

## Next Phase

- add macOS/Linux binary packaging
- move from local `pip install ./packages/storyseed-python` to publishable wheels
- add CI matrix builds
- add website install docs and downloadable releases
- serve install and pricing content from `apps/website`
