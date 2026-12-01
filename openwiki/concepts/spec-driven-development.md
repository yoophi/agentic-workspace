---
type: development workflow
title: SpecKit-based change design
description: A verifiable workflow for designing large changes with SpecKit artifacts, the repository constitution, Workbench seams, generated contracts, and focused tests.
tags: [speckit, specification, architecture, verification, workbench]
verified:
  - by: openwiki/0.9.0
    at: 2026-12-01T15:21:58.637Z
sources:
  - id: openwiki-source-0aa99033004a3a7b2c22c940
    resource: repo://.specify/feature.json
  - id: openwiki-source-bff475d8fa855e3592cfedc2
    resource: repo://.specify/memory/constitution.md
  - id: openwiki-source-40c6c36ebb2091923abbb4bf
    resource: repo://.specify/templates/plan-template.md
  - id: openwiki-source-17490858d672c7bde4ca27ce
    resource: repo://.specify/templates/spec-template.md
  - id: openwiki-source-2fe3a0190e28e683a9144cb9
    resource: repo://.specify/templates/tasks-template.md
  - id: openwiki-source-f9cfb243e2af63b22910dffd
    resource: repo://CONTEXT-MAP.md
  - id: openwiki-source-58f0a62859efa372a14c9331
    resource: repo://crates/workbench-core/src/domain/agent_run_settings.rs
  - id: openwiki-source-94910d0c366d3fdf65c47853
    resource: repo://crates/workbench-protocol/src/events/run.rs
  - id: openwiki-source-5fadf50eca6dcee7d474b764
    resource: repo://crates/workbench-protocol/src/openapi.rs
  - id: openwiki-source-a42f8b315a183752263f8168
    resource: repo://crates/workbench-protocol/src/operations/agent_run_settings.rs
  - id: openwiki-source-5eba94ec22b57bdfa2577551
    resource: repo://docs/workbench-seam.md
  - id: openwiki-source-beb9a486ac8312eff9bd72a5
    resource: repo://packages/workbench-client/package.json
  - id: openwiki-source-9b031932ef6d63558632dc53
    resource: repo://specs/037-workbench-seam/plan.md
  - id: openwiki-source-9a91b11078d7e41c023e5a46
    resource: repo://specs/037-workbench-seam/quickstart.md
  - id: openwiki-source-c69ce6fee4b194f6c8cad4b0
    resource: repo://specs/037-workbench-seam/spec.md
  - id: openwiki-source-f927c6a062369f3d0091f6cf
    resource: repo://specs/042-workbench-http/contracts/workbench-http.md
  - id: openwiki-source-33f80aa87ed42ad05b6063ae
    resource: repo://specs/047-rust-client-cli/spec.md
generated: { by: "openwiki/0.9.0", at: "2026-12-01T15:21:58.637Z" }
---

# SpecKit-based change design

Spec-driven development in this repository is a way to make a large change **explainable and checkable before it is broadly implemented**. It is not a rule that every edit needs a new specification. Use it when a change crosses ownership boundaries, persists state, introduces or changes a wire contract, affects more than one app/crate/package, or has failure and recovery semantics that cannot safely be inferred from a UI-only happy path.

The durable record is the feature directory under [`specs/`](../../specs/), selected by [`.specify/feature.json`](../../.specify/feature.json). The active feature currently points to `specs/047-rust-client-cli`; this pointer is coordination metadata, not evidence that unrelated specifications are complete.

> **Current architectural context.** Earlier documents describe a native Ralph Loop-centric agent experience, but the current Workbench work after `specs/037-workbench-seam` is organized around a server-owned `Workbench` seam and client adapters. The protocol still carries Ralph-loop-related run-settings and event DTOs; therefore, do not claim that those settings or historical event vocabulary have vanished. Treat them as compatibility/domain data unless a current specification explicitly changes their behavior.

## The artifact chain

A feature specification should form a traceable chain from an observable need to executable proof. SpecKit's templates make that chain explicit:

```mermaid
flowchart TD
    Need["Change request"] --> Spec["spec.md\nscenarios requirements boundaries"]
    Constitution["constitution.md\nrepository constraints"] --> Spec
    Spec --> Research["research.md\nunknowns and decisions"]
    Research --> Plan["plan.md\ntechnical context and design"]
    Plan --> Model["data-model.md and contracts"]
    Model --> Tasks["tasks.md\nordered independently testable work"]
    Tasks --> Code["implementation"]
    Code --> Proof["focused tests quickstart and review evidence"]
    Model --> Generated["generated API and client artifacts"]
    Generated --> Drift["regenerate then diff check"]
    Proof --> Review["review and delivery decision"]
```

This diagram shows the intended evidence flow: a requirement constrains implementation through a plan and contracts, while generation and tests detect whether the implementation still conforms.

### 1. Start with `spec.md`, not a file list

`spec.md` describes user stories in priority order, independently testable acceptance scenarios, edge cases, functional requirements, scope assumptions, and measurable success criteria. It also has a mandatory Constitution Alignment section. This is where the team states what must remain unchanged—for example, an existing storage format or user-visible error text—and what is deliberately outside the slice.

A useful specification names behavior rather than prematurely naming a function. For a state-changing operation, include cases for duplicate delivery, interrupted execution, authorization, and concurrent requests when they matter. For an interface migration, require comparable results across both the old and new paths rather than assuming a new transport preserves semantics.

### 2. Use research to close consequential unknowns

`research.md` records the alternatives and evidence that decide the plan: existing callers and state owners, library constraints, persistence failure modes, security boundaries, and migration risks. The plan template then records runtime versions, dependencies, storage, target platform, verification commands, constraints, and a concrete directory decision.

Do not hide an unresolved architectural violation in prose. The repository constitution requires a planning and pre-completion compliance review; a genuine exception belongs in the plan's **Complexity Tracking** table with the rejected simpler alternative.

### 3. Make contracts and models implementation-facing

Use `data-model.md` for stable entities, identities, state transitions, ownership, and invariants. Use `contracts/` for boundaries a consumer can observe: HTTP/WS behavior, CLI output, Tauri compatibility, errors, authorization, or generated schemas. `quickstart.md` should be a runnable validation guide, not a marketing introduction.

Finally, organize `tasks.md` by independently deliverable user story. A task has an exact path; `[P]` means it can proceed independently. Constitution-required tests for pure logic, shared code, and safety boundaries are not optional and should be planned before or alongside implementation.

## The constitution is a design gate

The repository constitution at [`.specify/memory/constitution.md`](../../.specify/memory/constitution.md) applies to every plan. Its practical consequences are:

- Put app-specific code in `apps/*`, reusable TypeScript in `packages/*`, and reusable Rust in `crates/*`; do not use direct app-to-app imports.
- Keep frontend work in Feature-Sliced Design layers and keep generated shadcn/ui components under `components/ui`.
- Preserve backend hexagonal boundaries: domain and ports remain independent of Tauri, filesystem, persistence, and UI; Tauri commands are thin inbound adapters rather than business logic or persistence sites.
- Share a pure core before sharing UI, and verify every affected consumer when a shared package or crate changes.
- Plan fixture/unit tests for pure logic and safety tests for filesystem roots, persistence, sessions, permissions, and exchanges.

The [context map](../../CONTEXT-MAP.md) sharpens this for Workbench: Workbench owns shared projects, prompts, goals, settings, repository/file access, and operations; the desktop shell owns presentation state such as windows, fonts, and layout. A change design should explicitly classify each proposed state and command against that boundary before deciding its transport or storage.

## `037` changed the kind of specification needed

`specs/037-workbench-seam` was the first vertical slice of the server/client migration. Instead of converting all Tauri commands at once, it introduced the typed `Workbench` boundary and exercised it with `project.list`, `project.create`, and `system.describe`. The same call contract was tested through Tauri compatibility, an in-memory path, and a test HTTP path.

That decision established a repeatable change pattern:

1. Define an operation and its input/output/fault contract in `workbench-protocol`.
2. Put authorization, validation, dispatch, idempotency, and state ownership behind `Workbench.call` in `workbench-core`.
3. Keep the existing Tauri command as a compatibility adapter while the client transition is incomplete.
4. Add fixtures that execute equivalent cases on each exposed path.
5. Generate contracts and verify that committed output has not drifted.

For mutations, `037` also made intent-first persistence part of the design, rather than treating a successful handler return as proof of durability. The operation ledger records `pending`, `applied`, `failed`, or `unknown`; the aggregate revision is retained separately from expiring ledger rows; restart reconciliation does not silently rerun uncertain work. This is the appropriate level for a large-change spec to express failure semantics: at the state/operation boundary, not as incidental retry code in each caller.

```mermaid
sequenceDiagram
    participant Caller as Desktop client or test
    participant Compat as Compatibility adapter
    participant Net as HTTP adapter
    participant WB as Workbench.call
    participant Ledger as Operation ledger
    participant Store as Aggregate store
    Caller->>Compat: legacy command during migration
    Compat->>WB: CallRequest
    Caller->>Net: network call when enabled
    Net->>WB: CallRequest
    WB->>WB: authorize validate dispatch
    WB->>Ledger: record pending intent
    WB->>Store: apply under aggregate boundary
    WB->>Ledger: record applied result and revision
    WB-->>Compat: CallReply or WorkbenchFault
    WB-->>Net: CallReply or WorkbenchFault
```

This diagram shows why adapters should stay thin: both adapter paths must reach the same authorization, mutation, and result semantics.

## Generated contracts are part of the definition of done

The operation registry is the contract source for the Workbench seam. `workbench-protocol` programmatically builds OpenAPI `oneOf` request and result schemas from `operations::OPERATIONS`; each variant has a fixed `operation` value so TypeScript can form a discriminated union. It also includes event schemas. The generated OpenAPI document is committed at `crates/workbench-protocol/openapi/workbench.openapi.json`.

[`@yoophi/workbench-client`](../../packages/workbench-client/package.json) regenerates that OpenAPI output, `src/generated/workbench.ts`, and operation kinds. The normal check is:

```sh
pnpm run generate:contracts
git diff --exit-code -- crates/workbench-protocol/openapi packages/workbench-client/src/generated
pnpm --filter @yoophi/workbench-client check-types
pnpm --filter @yoophi/workbench-client test
```

A clean diff is necessary but not sufficient. Include contract fixtures and type tests that prove a request variant correlates to its correct output variant. When changing event schemas, validate the event registry, OpenAPI representation, generated `EventMap`, and the real subscription path together.

The relation to the later Workbench specifications is deliberate:

- `037` introduced the registry, generated OpenAPI, TypeScript `OperationMap`, committed artifacts, and regeneration-plus-diff guard.
- `039` extended the same registry approach to event schemas and typed event bodies.
- `042` made the generated protocol operational through the loopback HTTP/WS adapter; its transport contract defines authentication, exact Host/Origin checks, single-use event tickets, `hello` after subscription registration, bounded bodies, and problem responses.
- `043` moved frontend server-owned calls and events to that generated client/transport while retaining the compatibility path as a migration fallback.
- `044` moved composition to an independent server process; desktop external mode is a client, while embedded mode remains a transitional/test path.
- `047` is implementing a Rust client and `aw` CLI against the existing server contract. Its scope explicitly preserves unresolved production gates rather than treating controlled fixtures as proof of packaging, containment, TUI, MCP, or cross-platform completion.

Thus, an OpenAPI or generated-TypeScript diff is not cosmetic churn. It means an operation/event boundary may have changed, and the specification must name its consumer impact and compatible migration path.

## Designing a large Workbench change

Use this checklist before implementation:

1. **Identify the owner.** Is the state server-owned Workbench state, client presentation state, or an external resource? Do not turn a window label into a domain identity; use Workbench identities such as principal, bench, run, stream, or aggregate where applicable.
2. **Choose the operation semantics.** Mark it query or command. Commands require a distinct request ID and idempotency key; describe retry and `Outcome` behavior, expected revision where relevant, and whether external side effects can be reconciled only to `unknown`.
3. **Define transport-independent behavior first.** Specify `Workbench.call`/`Workbench.events` behavior before adding a route, Tauri command, MCP projection, or CLI spelling. An adapter must not become a second implementation.
4. **Specify event recovery where state is observed asynchronously.** State events are ordered per stream and replayable within retention; notification events instruct clients to re-read. A gap, epoch change, or slow subscriber requires resynchronization rather than guessed cursors.
5. **Generate, then inspect drift.** Update descriptors and DTOs, regenerate artifacts, review the wire diff, and add compatibility/type fixtures before consumers are changed.
6. **Prove the narrowest meaningful boundary.** Use direct core tests for ownership, ledger, race, and recovery rules; use router/WS tests for serialization and authentication; use app/client tests for transport selection and UI behavior. Do not claim an actual server, installed desktop build, or agent subprocess behavior from a fake-peer-only test.
7. **Record what remains unproven.** Put excluded platforms, packaging, migration, process containment, and deferred operations in the spec/review handoff. A green focused suite is evidence for its stated boundary, not blanket production readiness.

## Focused verification matrix

| Change risk | Focused evidence |
|---|---|
| Shared Rust/TypeScript contract changed | OpenAPI export, generated-artifact diff, type tests, protocol fixtures |
| Compatibility adapter migration | Same fixtures through compatibility and Workbench paths; preserve specified user-visible errors |
| Command persistence or retry | Ledger crash-point, idempotency, revision-retention, and concurrent-write tests |
| Ownership or permissions | Principal/bench/run cross-owner rejection tests; never rely only on UI filtering |
| HTTP/WS exposure | Production-router tests for bearer/Host/Origin/ticket rules, limits, faults, and disconnect semantics |
| Event reconnection | Cursor-after-successful-application tests, gap/epoch recovery, live/snapshot merge tests |
| Shared crate/package | Its own tests plus checks/tests for every affected consumer required by the constitution |
| CLI/client | Golden stdout/stderr/exit tests plus controlled and, when claimed, actual-server wire evidence |

Useful baseline commands from the `037` quickstart are:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p workbench-protocol -p workbench-core -p agentic-workbench
```

Run narrower commands while developing, then run the plan's affected-consumer checks before declaring the feature complete. For the active Rust client/CLI work, follow [`specs/047-rust-client-cli/quickstart.md`](../../specs/047-rust-client-cli/quickstart.md); it distinguishes ordinary unit checks from the explicit actual-wire script.

## Reading order and related pages

- Start with [Workbench Server Seam](../architecture/workbench-server-seam.md) for the current ownership and adapter boundary.
- Read [Workbench State and Reliability](workbench-state-and-reliability.md) for lifecycle, event, and reliability concepts.
- Use [Verification and Contracts](../testing/verification-and-contracts.md) when selecting tests and interpreting their evidence scope.
- See the [OpenWiki quickstart](../quickstart.md) for repository navigation and evidence conventions.
- For the full rationale and migration phases, read [`docs/client-server-architecture-research.md`](../../docs/client-server-architecture-research.md), [`docs/workbench-seam.md`](../../docs/workbench-seam.md), and the relevant numbered specification under [`specs/`](../../specs/).
