---
type: architecture boundary
title: System Boundaries and Assembly
description: Ownership and dependency directions across the pnpm/Turbo and Cargo workspaces, with the Workbench core, host, server adapter, and protocol seam at the center.
tags: [architecture, workspace, rust, pnpm, workbench]
verified:
  - by: openwiki/0.9.0
    at: 2026-12-01T15:21:58.637Z
sources:
  - id: openwiki-source-4e4d95d59a28b3cbdf4880d9
    resource: repo://apps/agentic-workbench-server/Cargo.toml
  - id: openwiki-source-26e224772a6e0abf53093e71
    resource: repo://apps/agentic-workbench-server/src/main.rs
  - id: openwiki-source-f8189ebc44f72c9f3c31ead1
    resource: repo://apps/agentic-workbench/package.json
  - id: openwiki-source-63d2cee9587982bd0fc347c0
    resource: repo://apps/agentic-workbench/src-tauri/Cargo.toml
  - id: openwiki-source-e04d04bd89fce6a798e04b14
    resource: repo://apps/agentic-workbench/src-tauri/src/lib.rs
  - id: openwiki-source-52854d048ae076c2119a95b9
    resource: repo://apps/aw-cli/Cargo.toml
  - id: openwiki-source-b3ef5b63b57334deaa0c717d
    resource: repo://apps/aw-cli/src/main.rs
  - id: openwiki-source-9d8a81b8ce536752db25ac6b
    resource: repo://apps/aw-tui/Cargo.toml
  - id: openwiki-source-1f8180b1ccb5379ca8a02f59
    resource: repo://apps/aw-tui/src/lib.rs
  - id: openwiki-source-651d1fb6c9e49916a916ab51
    resource: repo://Cargo.toml
  - id: openwiki-source-50bb5025cf928a199a316b6c
    resource: repo://crates/workbench-core/Cargo.toml
  - id: openwiki-source-0b4f2cacc77540f130c3cb00
    resource: repo://crates/workbench-host/Cargo.toml
  - id: openwiki-source-d6452cd3ff7d29570452f547
    resource: repo://crates/workbench-host/src/assembly.rs
  - id: openwiki-source-dc5b50a89470d4c0d8ee77f7
    resource: repo://crates/workbench-host/src/lib.rs
  - id: openwiki-source-d720dc45f8503fc68384bc0d
    resource: repo://crates/workbench-host/src/lifecycle/server.rs
  - id: openwiki-source-4d4abc25695f8288de8f55e9
    resource: repo://crates/workbench-protocol/Cargo.toml
  - id: openwiki-source-240ab6ae0f189792700d660c
    resource: repo://crates/workbench-protocol/src/lib.rs
  - id: openwiki-source-b7ebc6bbcf4d1701a2d7ae0b
    resource: repo://crates/workbench-server/src/lib.rs
  - id: openwiki-source-beb9a486ac8312eff9bd72a5
    resource: repo://packages/workbench-client/package.json
  - id: openwiki-source-40275cb92c3610938f16ade3
    resource: repo://pnpm-workspace.yaml
  - id: openwiki-source-440ae1e215cb02721dda855c
    resource: repo://turbo.json
generated: { by: "openwiki/0.9.0", at: "2026-12-01T15:21:58.637Z" }
---

# System Boundaries and Assembly

This repository has two build-workspace systems, joined at product packaging rather than by a single language-level dependency graph:

- The root Cargo workspace includes shared crates, `aw-cli`, `aw-tui`, the Agentic Workbench Tauri crate, and `agentic-workbench-server`. Cargo therefore resolves and tests those Rust components together.
- The root pnpm workspace covers `apps/*` and `packages/*`. Turbo runs application/package tasks and orders `build`, `check-types`, and `test` through each task's dependency graph. It deliberately does not cache persistent development, preview, Storybook, or Tauri-development tasks.

The desktop product spans both: `apps/agentic-workbench` is a Vite/React package and its `src-tauri` Rust crate supplies the native shell. Shared TypeScript packages are consumed through pnpm workspace dependencies; in particular, `@yoophi/workbench-client` generates its TypeScript contract artifacts from the Rust `workbench-protocol` OpenAPI and operation-kind exporters. This is a contract-generation boundary, not a claim that TypeScript imports Rust at runtime.

## Workbench ownership model

The Workbench is divided by responsibility, from stable wire vocabulary toward composition and process entrypoints:

| Component | Owns | Depends toward |
| --- | --- | --- |
| `workbench-protocol` | The transport-neutral `Workbench` trait, request/reply/fault and event DTOs, operation descriptors, protocol revision/version, and OpenAPI assembly. It has no Tauri, storage, or process dependency. | No Workbench implementation crate. |
| `workbench-core` | The `Workbench` implementation and runtime: operation registry, storage coordination, SQLite operation ledger, project domain, and runtime adapters. | `workbench-protocol` and lower-level domain integrations. |
| `workbench-server` | The inbound HTTP/WebSocket adapter. It invokes only the protocol `Workbench` contract and owns loopback routing, request guards, CORS policy, authentication integration, tickets, and accepted-call/subscription draining. | `workbench-protocol`, not `workbench-core`. |
| `workbench-host` | Desktop-independent assembly and lifecycle. It bootstraps core, starts and binds MCP, starts the HTTP/WS adapter, attaches server-host services to the runtime, and owns server lifecycle primitives. | `workbench-core`, `workbench-protocol`, and `workbench-server`. |
| `agentic-workbench-server` | The independent-server composition root and command-line process interface: `serve`, `ensure`, `status`, and `stop`. | `workbench-host`. |

```mermaid
flowchart TD
  Protocol["workbench-protocol\nwire contract and OpenAPI"]
  Core["workbench-core\nruntime and persisted domain"]
  Adapter["workbench-server\nHTTP and WebSocket adapter"]
  Host["workbench-host\nassembly, MCP, lifecycle"]
  Standalone["agentic-workbench-server\nindependent process"]
  Desktop["Agentic Workbench Tauri shell"]
  Cli["aw-cli"]
  Tui["aw-tui"]
  RustClient["workbench-client"]
  TsClient["@yoophi/workbench-client"]
  Web["React and Vite desktop UI"]

  Core --> Protocol
  Adapter --> Protocol
  Host --> Core
  Host --> Adapter
  Host --> Protocol
  Standalone --> Host
  Desktop --> Host
  Desktop --> RustClient
  Cli --> RustClient
  Cli --> Tui
  Cli --> Protocol
  Tui --> RustClient
  Tui --> Protocol
  RustClient --> Protocol
  Web --> TsClient
  TsClient -. "generated from OpenAPI" .-> Protocol
```

*The dependency direction keeps the contract below implementations, puts assembly in `workbench-host`, and lets multiple clients reach the same Workbench seam.*

`workbench-host::assembly::assemble` is the central composition mechanism. It creates the `WorkbenchRuntime`, installs the MCP launch decorator and starts MCP, then tries to start the HTTP endpoint. HTTP start failure is represented in `HostAssembly` while leaving the runtime and MCP usable. A caller may supply a desktop bridge through `RuntimeAdapters`; the standalone server supplies production adapters without desktop presentation, so server code does not need to know about windows.

This separation is intentional: do not place new cross-client Workbench domain behavior in the Tauri backend merely because the desktop is the most visible consumer. Add transport-neutral behavior to `workbench-protocol` and its implementation to `workbench-core`; expose it through `workbench-server` where it is a network operation; keep wiring and lifecycle policy in `workbench-host`; and adapt desktop-only window behavior at the Tauri edge.

## Entrypoints and operating modes

### Independent server

`agentic-workbench-server` is a thin process entrypoint over host lifecycle APIs. `serve --data-dir <dir>` acquires the per-data-directory owner lock, rejects a newer storage schema before bootstrap, assembles the host, publishes an authenticated endpoint descriptor only after readiness, and then runs the lifecycle monitor. `ensure`, `status`, and `stop` are separate operational commands against the same data directory.

The owner lock is a storage invariant: it remains held until the host and runtime have stopped, preventing a second server from writing the same data directory while teardown work can still write. On normal shutdown, host shutdown closes acceptance, closes benches, drains HTTP/MCP work, removes its own descriptor, and then releases ownership. Signals force stopping; the implementation imposes a cap and records when remaining calls must be abandoned.

The network adapter is loopback-only and treats the server boundary as security-sensitive: it validates Host and Origin, requires bearer credentials except for liveness, constrains request bodies, issues one-use event tickets, and tracks accepted calls separately from client connections. An accepted call is server-owned and is drained even if its original connection disappears.

### Desktop shell

The Tauri shell defaults to **external** mode. At first connection it discovers the server executable, asks the desktop client to ensure a server, and uses leases/window credentials to connect to that server; closing the desktop releases its lease without closing server-owned benches. `AW_WORKBENCH_MODE=embedded` selects the compatibility path: the shell first claims embedded ownership and then uses the same `workbench-host` assembly with a Tauri desktop bridge. Thus embedded mode is still an assembly consumer, not the owner of all Workbench domain logic.

The Tauri crate continues to own native integration: menus, dialogs, native window lifecycle, command registration, local appearance preferences, and a bridge for desktop delivery. Its command surface is an inbound shell API, while reusable runtime, protocol, and server lifecycle responsibilities are outside it.

### CLI and TUI

`aw-cli` is a separate binary composition root. It parses commands, installs interrupt handling before submitting work, applies a request deadline, and produces bounded safe output; `--acp` transfers control to `aw-tui`. Both `aw-cli` and `aw-tui` depend on `workbench-client` and `workbench-protocol`, so they are clients of the existing server seam rather than alternate hosts of core state. The TUI additionally owns terminal initialization/restoration and cancels its open sessions during shutdown.

## Change and verification boundaries

Choose the narrowest layer that owns a change:

1. **Contract change:** modify `workbench-protocol`, then regenerate `@yoophi/workbench-client` with `pnpm --filter @yoophi/workbench-client generate`; update Rust and TypeScript clients/adapter tests together.
2. **Domain/runtime change:** modify `workbench-core`; preserve its protocol-facing behavior and persistence/recovery invariants.
3. **Transport/security change:** modify `workbench-server` or host HTTP assembly. Exercise HTTP security, disconnect/retry, shutdown, and event-ticket coverage rather than testing only an in-process runtime.
4. **Lifecycle/composition change:** modify `workbench-host` and validate independent-server process behavior, ownership, window-token, and draining tests.
5. **Consumer presentation change:** keep it in the Tauri shell, CLI, TUI, or React/package boundary unless it must become a shared Workbench capability.

Useful focused suites reflect those boundaries: `crates/workbench-core/tests/http_security.rs`, `http_disconnect_retry.rs`, and `server_stop.rs` exercise seam and shutdown invariants; `crates/workbench-host/tests/window_tokens.rs`, `window_retire_http.rs`, and `wait_stop.rs` cover host lifecycle behavior; `apps/agentic-workbench-server/tests/process.rs` exercises the independent process; and `apps/aw-cli/tests/actual_server.rs` covers a client against a real server. For workspace-wide JavaScript/TypeScript task execution use `pnpm test`, `pnpm check-types`, or the root Turbo scripts; use Cargo commands for Rust workspace validation.

See [Workbench Server Seam](workbench-server-seam.md) for the transport contract, [Shared Code and Apps](../concepts/shared-code-and-apps.md) for reuse guidance, [Quickstart](../quickstart.md) for entrypoint commands, [Verification and Contracts](../testing/verification-and-contracts.md) for test strategy, and [Desktop Agent Session](../workflows/desktop-agent-session.md) for desktop-client flow details.
