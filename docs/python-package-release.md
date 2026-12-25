# StorySeed Python Package Release

## Scope

This document describes how to build and prepare the `packages/omnidraw-python` distribution package.

The current package is Windows-first and bundles a prebuilt Rust `omnidraw` MCP binary into the Python distribution.

## Package Location

- `packages/omnidraw-python`

## Current Release Shape

- source distribution: `sdist`
- wheel: platform-aware wheel containing the bundled Rust binary

## Release Checklist

1. update version in:
   - `packages/omnidraw-python/pyproject.toml`
   - `packages/omnidraw-python/src/omnidraw_launcher/__init__.py`
2. build the Rust release binary
3. build the Python package artifacts
4. verify launcher diagnostics against the installed package
5. publish or distribute the artifacts

## Local Build

From the repo root:

```powershell
.\scripts\build-omnidraw-python-dist.ps1
```

What the script does:

1. builds `crates/omnidraw-mcp` into `zzbuild-live/release/omnidraw.exe`
2. sets `OMNIDRAW_PACKAGE_BINARY`
3. runs `python -m build packages/omnidraw-python`

Expected output:

- `packages/omnidraw-python/dist/`

## Local Reinstall Loop

For daily development, use:

```powershell
.\scripts\reinstall-omnidraw-local.ps1
```

This is separate from release packaging:

- `reinstall-omnidraw-local.ps1` is for local MCP use
- `build-omnidraw-python-dist.ps1` is for producing distributable artifacts

## Current Constraints

- package flow is still Windows-first
- macOS/Linux binary packaging is not implemented yet
- no CI build matrix yet
- no package publish automation yet

## Next Release Improvements

- add CI-built multi-platform binaries
- produce publishable wheels per target platform
- add Twine upload guidance once package publication is enabled
