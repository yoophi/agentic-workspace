---
type: quickstart guide
title: Agentic Workspace Quickstart
description: Start, validate, and navigate the Agentic Workspace monorepo. Route desktop, server, ACP, shared-code, testing, and SpecKit work to the page that owns its operational and architectural details.
tags: [agentic-workspace, monorepo, workbench, quickstart]
verified:
  - by: openwiki/0.9.0
    at: 2026-12-01T15:21:58.637Z
sources:
  - id: openwiki-source-846e7f6440c6b75d9f0bb306
    resource: repo://.github/workflows/quality.yml
  - id: openwiki-source-4e4d95d59a28b3cbdf4880d9
    resource: repo://apps/agentic-workbench-server/Cargo.toml
  - id: openwiki-source-26e224772a6e0abf53093e71
    resource: repo://apps/agentic-workbench-server/src/main.rs
  - id: openwiki-source-59b76e46e1c4691e8ae6407f
    resource: repo://apps/ask-code/package.json
  - id: openwiki-source-52854d048ae076c2119a95b9
    resource: repo://apps/aw-cli/Cargo.toml
  - id: openwiki-source-9d8a81b8ce536752db25ac6b
    resource: repo://apps/aw-tui/Cargo.toml
  - id: openwiki-source-bde5ac61bb90518aa0919d40
    resource: repo://apps/git-explorer/package.json
  - id: openwiki-source-6c1718954fad398796f8a0e5
    resource: repo://apps/hushline/package.json
  - id: openwiki-source-36951f1eaf53267a7eb2c20a
    resource: repo://apps/markdown-annotator/package.json
  - id: openwiki-source-651d1fb6c9e49916a916ab51
    resource: repo://Cargo.toml
  - id: openwiki-source-4d4abc25695f8288de8f55e9
    resource: repo://crates/workbench-protocol/Cargo.toml
  - id: openwiki-source-5b54a58d1b51cd490b0e7162
    resource: repo://package.json
  - id: openwiki-source-40275cb92c3610938f16ade3
    resource: repo://pnpm-workspace.yaml
  - id: openwiki-source-23775c3de52f3ab95a13cb8b
    resource: repo://README.md
  - id: openwiki-source-440ae1e215cb02721dda855c
    resource: repo://turbo.json
generated: { by: "openwiki/0.9.0", at: "2026-12-01T15:21:58.637Z" }
---

# Agentic Workspace Quickstart

Agentic Workspace is a pnpm/Turbo and Cargo monorepo for local, agent-assisted development tools. Its primary product is **Agentic Workbench (AW)**: a Tauri desktop client for local projects, Git worktrees, and ACP agent runs. The current Workbench architecture also has a standalone `agentic-workbench-server`; desktop, terminal, and command-line clients belong on the client side of that server boundary rather than treating the desktop backend as the only runtime.

## Start here

### Prerequisites and installation

Use Node.js with Corepack, the repository-pinned pnpm version, a Rust toolchain, Git, and the OS prerequisites required by Tauri desktop applications. Install workspace dependencies from the repository root:

```sh
corepack enable
pnpm install
```

`pnpm-workspace.yaml` includes `apps/*` and `packages/*`; the root Cargo workspace includes the Rust crates, the Workbench server, the terminal and CLI clients, and Tauri backends. Consequently, root commands are the normal entry point for cross-package frontend work, while the Cargo workspace is the entry point for Rust-wide checks.

### Run a desktop application

From the repository root, start AW with either of these commands:

```sh
pnpm run tauri:dev
pnpm run tauri:dev:workbench
```

The root also exposes targeted Tauri development commands for the other desktop apps:

```sh
pnpm run tauri:dev:ask-code
pnpm run tauri:dev:annotator
pnpm run tauri:dev:git
```

`apps/hushline` has its own Tauri script; run it from that application directory:

```sh
pnpm run tauri:dev
```

For frontend-only iteration, use the corresponding root Turbo command:

```sh
pnpm run dev:workbench
pnpm run dev:ask-code
pnpm run dev:annotator
pnpm run dev:git
```

The root scripts deliberately target individual workspace packages with Turbo. Use an app-local script only when working in that app and its `package.json` defines the needed command.

## Choose the right guide

| If you are changing or investigating… | Read this page first |
| --- | --- |
| workspace membership, app/crate/package ownership, or dependency direction | [System boundaries and composition](architecture/system-boundaries.md) |
| the Workbench HTTP/WebSocket contract, desktop transport bootstrap, or embedded versus external server behavior | [Workbench server-client seam](architecture/workbench-server-seam.md) |
| starting, inspecting, stopping, recovering, or releasing the standalone server and desktop integration | [Server lifecycle and desktop operations](operations/server-lifecycle.md) |
| a desktop or terminal session, project/worktree selection, run streaming, permissions, or resumption | [Desktop and TUI agent sessions](workflows/desktop-agent-session.md) |
| ACP execution, agent catalog configuration, process/environment injection, or MCP capabilities | [ACP runtime and MCP integration](integrations/acp-and-mcp.md) |
| coordinator/child work, exchange, panel visibility, recovery, or handoff | [Orchestration and agent exchange](workflows/orchestration-and-agent-exchange.md) |
| persistence, event delivery, restart semantics, or retry behavior | [Workbench state and reliability](concepts/workbench-state-and-reliability.md) |
| a reusable Git, Markdown, ACP, Workbench-client, or UI module; or a companion app | [Shared code and companion apps](concepts/shared-code-and-apps.md) |
| a feature that needs a spec, plan, tasks, or constitution-aligned design | [SpecKit-driven change design](concepts/spec-driven-development.md) |
| generated OpenAPI artifacts, TypeScript/Rust parity, focused tests, or CI gates | [Verification, contracts, and CI](testing/verification-and-contracts.md) |

## Working map

- **Agentic Workbench** — `apps/agentic-workbench` is the main React/Vite/Tauri desktop surface. It consumes shared agent, Git, Markdown annotation, and Workbench-client packages. Its server-facing changes should be assessed through the server seam rather than changed as desktop-only behavior.
- **Server and non-desktop clients** — `apps/agentic-workbench-server` is the standalone composition root. `apps/aw-tui` is the interactive terminal client, and `apps/aw-cli` provides the `aw` command-line client. The server lifecycle guide owns their connection and process-management expectations.
- **Companion apps** — `apps/ask-code`, `apps/markdown-annotator`, `apps/git-explorer`, and `apps/hushline` are separate desktop applications. They are not substitute entry points for Workbench server behavior; consult the shared-code guide before moving code between them and AW.
- **Shared layers** — `crates/acp-agent-core` and `crates/git-core` hold reusable Rust domains. `packages/*` contains reusable TypeScript packages, including `agent-client`, `workbench-client`, Git UI/graph, Markdown annotation, UI, and workspace refresh functionality. The shared-code guide explains the promotion boundary.
- **Contract layer** — `crates/workbench-protocol` defines the Workbench server-client wire contract and OpenAPI generation; generated TypeScript client artifacts live under `packages/workbench-client`. Treat a protocol change as a contract change, not merely a Rust implementation edit.

## Verify before review

For the standard repository-wide quality path, run the same commands used by CI as appropriate to the change:

```sh
pnpm run generate:contracts
pnpm run check-types
pnpm run test
pnpm run build
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings -A clippy::double-must-use
cargo test --workspace --all-targets
```

CI generates contracts first and rejects a diff in `crates/workbench-protocol/openapi` or `packages/workbench-client/src/generated`. Therefore, after a protocol-affecting change, generate the artifacts and keep them synchronized before the TypeScript, build, and Rust gates. Use the verification guide to select narrower focused tests and to understand the contracts each gate protects.

## Safe first-change checklist

1. Identify the owning application or shared layer using the working map, then open the routed page before altering a boundary.
2. For server, protocol, session, or ACP work, trace the server-client and runtime guides before changing an API or process lifecycle.
3. For a substantial feature, create and maintain the SpecKit design artifacts before implementation.
4. Run the relevant focused checks during development, then use the CI-quality commands above before review.
