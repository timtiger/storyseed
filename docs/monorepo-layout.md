# StorySeed Monorepo Layout

## Goal

Keep all StorySeed code in one repository while separating stable product layers:

- Rust engine and MCP runtime
- install/distribution adapters
- future website and other apps

This document defines the long-term repository shape and the current transition strategy.

## Current Principle

StorySeed is primarily an AI-facing product.

- `crates/storyseed-core` is the drawing engine
- `crates/storyseed-mcp` is the main product runtime exposed to AI clients
- the Python launcher is an install/distribution layer for local MCP usage
- future website work should live alongside these modules, not in a separate repo

## Long-Term Top-Level Layout

```text
storyseed/
  crates/
    storyseed-core/
    storyseed-mcp/
  packages/
    storyseed-python/
  apps/
    website/
  docs/
  examples/
  scripts/
```

## Layer Responsibilities

### `crates/`

Rust source of truth.

- `storyseed-core`: scene model, replay, rendering, export
- `storyseed-mcp`: MCP tools, project/session model, license/runtime orchestration

Rules:

- business logic belongs here first
- AI-facing capabilities should land in `storyseed-mcp`
- no website-specific UI code should enter `crates/`

### `packages/`

Install and distribution adapters.

Current first package:

- `packages/storyseed-python`: `pip install storyseed`, bundle or locate the Rust MCP binary, expose the `storyseed` command

Rules:

- packaging logic is allowed
- small bootstrap/runtime discovery logic is allowed
- core drawing logic must stay in Rust, not be reimplemented here

### `apps/`

User-facing applications.

Planned first app:

- `apps/website`: marketing site, install docs, pricing, payment entry, download guidance

Recommended stack:

- React / Next.js for website UI
- Rust remains the preferred language for core engine and future backend services

Rules:

- app-specific UI and product pages belong here
- app code should consume released capabilities from `crates/` / `packages/`, not duplicate them

## Transition Strategy

Current repository transition status:

- `crates/` is already the stable Rust source layer
- the Python launcher now lives in `packages/storyseed-python`
- `apps/website` exists as a placeholder for future web work

Next structural steps:

1. keep website build tooling isolated from Cargo
2. keep Rust workspace membership limited to Rust crates only
3. evolve `packages/storyseed-python` into a publishable package
4. add real website code under `apps/website` when web work starts

## Temporary Directories

These are build/output directories, not long-term modules:

- `target/`
- `zzbuild/`
- `zzbuild-live/`
- `zzbuild-live2/`
- `build/`
- `dist/`
- `*.egg-info/`

They should never be treated as product boundaries.

## Practical Rule Of Thumb

If a change answers one of these questions:

- "How does StorySeed render or save?" -> `crates/`
- "How does a user install or launch StorySeed locally?" -> `packages/`
- "How does a user learn, buy, or manage StorySeed on the web?" -> `apps/website`

use that layer and avoid mixing concerns.
