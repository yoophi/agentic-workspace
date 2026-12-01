---
type: workflow
title: 오케스트레이션과 에이전트 교환
description: Worktree-scoped coordinator and child orchestration, agent-to-agent exchange delivery, and the recovery boundaries between durable orchestration state and runtime event replay.
tags: [orchestration, agent-exchange, worktree, recovery, mcp]
verified:
  - by: openwiki/0.9.0
    at: 2026-12-01T15:21:58.637Z
sources:
  - id: openwiki-source-d479c06fbba079fe3b853dd6
    resource: repo://apps/agentic-workbench/src/features/agent-run/model/exchange-reconciler.test.ts
  - id: openwiki-source-50e0e8948593318689dd8923
    resource: repo://apps/agentic-workbench/src/features/agent-run/model/exchange-reconciler.ts
  - id: openwiki-source-bb61c2d17c267c8c11b123a4
    resource: repo://apps/agentic-workbench/src/features/agent-run/model/orchestration-workspace.ts
  - id: openwiki-source-3f524cf6282ff5479303813d
    resource: repo://apps/agentic-workbench/src/features/agent-run/ui/use-orchestration-workspace-updates.ts
  - id: openwiki-source-a8bafc93411a8215ead5af51
    resource: repo://crates/workbench-core/src/application/agent_exchange_service.rs
  - id: openwiki-source-f9720d32aec8f09257ee9f81
    resource: repo://crates/workbench-core/src/application/orchestration/agent_tools.rs
  - id: openwiki-source-d9d8b43c9b387163f31f429b
    resource: repo://crates/workbench-core/src/application/orchestration/runtime.rs
  - id: openwiki-source-ddd7d7b23d41321847513b4e
    resource: repo://crates/workbench-core/src/application/orchestration/service.rs
  - id: openwiki-source-2b825354b1f909ff832e1644
    resource: repo://crates/workbench-core/src/domain/agent_orchestration.rs
  - id: openwiki-source-7a101a9124bc1df644e3bef5
    resource: repo://crates/workbench-core/src/infrastructure/event_hub/mod.rs
  - id: openwiki-source-a4d775dc56df9363131ea283
    resource: repo://crates/workbench-core/src/infrastructure/exchange/in_memory_workspace_registry.rs
  - id: openwiki-source-3e14c878415d01f432514a9f
    resource: repo://crates/workbench-core/src/infrastructure/orchestration/worktree_guard.rs
  - id: openwiki-source-b444a8424f9bc7b6e0c0e240
    resource: repo://crates/workbench-host/src/mcp/orchestration_tool.rs
generated: { by: "openwiki/0.9.0", at: "2026-12-01T15:21:58.637Z" }
---

# 오케스트레이션과 에이전트 교환

Orchestration turns the Main agent of one worktree bench into a coordinator that can create and supervise a small, direct set of read-only child workers. It is deliberately separate from the more general **agent exchange** feature: orchestration records tasks, reports, command delivery, and coordinator generations; exchange delivers a prompt between registered UI panels. Both are scoped to the current bench/worktree so one window cannot operate another window's runs.

For runtime reliability concepts shared with the desktop, see [Workbench State and Reliability](../concepts/workbench-state-and-reliability.md). MCP/ACP authentication and capability boundaries are covered by [ACP and MCP](../integrations/acp-and-mcp.md); representative automated contracts are summarized in [Verification and Contracts](../testing/verification-and-contracts.md).

## Scope, topology, and authority

An `OrchestrationSession` is created for a canonical worktree path and is bound in memory to a bench. Its persisted state contains the topology, coordinator generations, tasks, reports, commands, notifications, dispatches, idempotency records, and a monotonically increasing `revision`; the bench binding itself is intentionally not serialized. The repository transaction boundary locks each normalized storage file while reading and committing the complete session set, preventing competing read-modify-write operations from silently overwriting each other.

The topology is a one-level star:

- Exactly one immutable `main-agent-run` node is `main`; every `child` must be a direct child of it. There can be at most eight nodes total, so at most seven children.
- A child holds a role profile and an optional `currentRunId` / assigned task. A task separately records its node assignment, attempt, generation, dependencies, reports, failure, and revision. Do not treat panel id, task id, and run id as interchangeable.
- A coordinator generation binds one active Main run. Binding a different Main run is rejected until an explicit, confirmed handoff creates a successor generation.
- Server state—not a token assertion or client-selected tool name—resolves whether a run is the active coordinator or the current child worker. The MCP host exposes only coordinator tools to the former and child reporting tools to the latter, and core performs the same authorization again.

The coordinator creates child tasks with `aw_create_child_task` (optionally selecting an idle child), launches/assigns them, sends commands, waits, collects reports, interrupts/cancels, retries, or reassigns. A child instead receives its own task and can report progress/result, request parent input, report a block, or send a parent message. Mutation requests carry a `requestId`; reusing it with a different normalized payload is a `duplicateConflict`, while stale expected workspace revisions are retryable `revisionConflict` errors.

## Delegation and child reporting

A user delegation requires an active Main generation and Main run. The service records a running root task plus a coordinator-targeted prompt dispatch, commits that snapshot, and then asks the agent engine to send the goal to the Main run. The coordinator can decompose it into ready or dependency-pending child tasks. A child launch reserves a run/task binding before execution so a first-turn report can be recognized, prepares the worker behind a start gate, then opens the gate only after registration; cancellation before that point prevents execution and rolls the reservation back.

```mermaid
sequenceDiagram
    participant User
    participant Desktop
    participant Core as Orchestration Core
    participant Main as Main Coordinator
    participant Child as Child Worker
    participant Store as Durable Session
    User->>Desktop: delegate goal
    Desktop->>Core: delegateGoal with revision
    Core->>Store: record root task and dispatch
    Core->>Main: send goal prompt
    Main->>Core: aw_create_child_task
    Core->>Store: create child task and reserve node
    Core->>Child: prepare then start read-only worker
    Child->>Core: aw_report_progress or aw_report_result
    Core->>Store: append report and revise task
    Core->>Main: deliver coordinator notification
    Core->>Desktop: workspace revision event
    Desktop->>Core: get workspace snapshot
```

*Coordinator delegation through child reporting, durable revision, and UI rehydration.*

Reports are durable evidence. A current child report may move the task to `inputRequired`, `blocked`, or `completed`; an explicit result sets `latestResultReportId` and makes the node idle. Every current report also creates a coordinator notification, which is delivered independently and becomes `processed` when the coordinator collects its results. A late report from a previous/revoked run is retained as evidence but cannot advance the current attempt or notify the successor coordinator.

File artifact references are read-only evidence: they must be workspace-relative and, when they resolve, must remain under the worktree (including after symlink resolution). An invalid artifact does not discard the report body; it is recorded among unresolved items.

## Task lifecycle, execution, and presentation

Task status is domain state; node execution and panel presentation are different axes. In particular, closing/detaching a child panel changes `presentationStatus` only. **It is never equivalent to cancelling the background task or its run.** Cancellation is an explicit task command/action, and retry/reassign first stop the current worker before incrementing the attempt and launching the replacement.

```mermaid
stateDiagram-v2
    [*] --> pending
    pending --> ready
    ready --> running
    ready --> cancelled
    running --> inputRequired
    running --> blocked
    running --> completed
    running --> failed
    running --> cancelled
    inputRequired --> running
    inputRequired --> blocked
    inputRequired --> failed
    inputRequired --> cancelled
    blocked --> ready
    blocked --> failed
    blocked --> cancelled
    failed --> ready
```

*Permitted task-status transitions; `completed` and `cancelled` are terminal, while `failed` may be retried to `ready`.*

`executionStatus` (`unassigned`, `starting`, `active`, `idle`, `stopped`) describes worker execution. `presentationStatus` (`background`, `attentionRequired`, `promoting`, `panel`, `detached`, `archived`) describes visibility. A child requesting input or reporting a block can require attention without changing execution ownership. The UI activity rail projects child tasks from the session and associates active child runs with runtime hydration status; it does not own or infer task cancellation.

Desktop presentation changes and other optimistic actions include `expectedRevision`. The UI listens for workspace revision events, ignores stale events, and fetches the authoritative snapshot when a newer revision arrives; a revision gap likewise requires rehydration rather than applying an invented local delta.

## Exchange: prompt transport through the UI

Exchange is panel-to-panel transport, not a server-side prompt injection. A window synchronizes its panel snapshot—worktree, revision, focused panel, status, and active run IDs—with `AgentExchangeService`. The service verifies that panel runs are active and owned by that bench, rejects closing targets and stale source/target run IDs, records an `accepted` exchange, and emits a requested event. The receiving desktop routes that event into the target panel and acknowledges either `delivered` or `rejected`; only that UI routing actually enqueues the prompt to an agent.

The client reconciler keeps a per-window ledger keyed by `requestId`:

1. Route a new accepted request at most once and retain the intended acknowledgement.
2. If acknowledgement fails, retry only the acknowledgement on a later live event or snapshot reconciliation—never route again from that ledger.
3. Treat a terminal server status (`delivered`, `rejected`, `failed`, or `cancelled`) as acknowledged.
4. After refresh, a new ledger can route an accepted exchange again; the downstream prompt uses `exchange-delivery:<requestId>` as its idempotency key, limiting delivery to once per run generation.

The exchange registry is in-memory and retains at most 500 exchanges per bench. It deduplicates an identical `requestId` payload and rejects a different payload under the same ID. It is therefore suitable for live delivery/reconciliation, not a durable work-history store.

## Recovery, runtime replay, and handoff

Recovery has two deliberately different sources of truth:

| Concern | Source and recovery scope | Limit |
| --- | --- | --- |
| Orchestration topology, task/report/command/notification state | Durable `OrchestrationSession` snapshot; recovery reconciles recorded runs against live bench-owned runs, rebuilds scheduler state, reconciles pending commands, reclaims notifications, and resumes notification delivery. | It cannot recreate a runtime stream that no longer exists. |
| Fine-grained run output/activity | Per-run EventHub journal, replayed after a sequence number. | The journal is bounded; a gap/eviction means missing event detail, so the UI refreshes the durable workspace snapshot rather than assuming it can replay history. |
| Panel-to-panel exchange | Live in-memory registry plus requested/status events; the client reconciles still-accepted exchanges from the exchange list. | Bench closure removes its snapshot and exchanges; it is not durable recovery. |

A recovered task is considered actively running only when its recorded node run is still owned by the bench and live. Scheduler reconciliation preserves in-flight launch/rollback ownership, restores slots for live running tasks, and queues ready tasks. Runtime commands are tied to the exact task attempt, node, and run; a stale binding produces `runtimeLost` instead of being delivered to a replacement worker.

Coordinator handoff is explicit and confirmation-gated. It supersedes the prior generation, records a handoff summary and successor link, assigns all nonterminal tasks to the successor generation, clears `awaitingHandoff`, and binds Main to the successor run. If Main simply ends, its nonterminal tasks remain marked `awaitingHandoff`; they should not be silently claimed by a new run. The runtime first verifies that the successor is a live run owned by the same bench (or an unclaimed planned run), and revokes the previous run's launch capability only after the handoff state commits.

Retry and reassignment are also fenced operations: they stop/revoke the existing worker, reset the task to `ready`, increment `attempt`, and launch the new binding. Run-terminal worktree verification applies a failure only if the task is still on the same attempt and the node still owns that exact run, preventing a late prior attempt from failing a successful retry. Read-only children are fingerprinted before and after execution; a worktree change fails the task for review rather than erasing the change.

## Operational guidance and change points

- Bootstrap or resume orchestration using the canonical worktree path, then bind the active Main run once. If the coordinator is inactive or busy, start/wait for Main rather than attempting a direct child mutation.
- Treat `revisionConflict`, `workerUnavailable`, and the structured `retryable` field as control signals. Refresh the snapshot before repeating a stale UI action; generate a new request for a genuinely new intent.
- Preserve request idempotency and exact `(task, attempt, node, run)` fencing when adding commands, reports, or worker lifecycle hooks. These checks are what make retries and late events safe.
- Add a coordinator/child capability by changing the core role authorization and tool operation mapping, then expose the matching MCP schema. Do not rely on UI visibility as authorization.
- When changing event retention or stream behavior, preserve the gap-to-snapshot fallback. A runtime journal improves live hydration; it is not a replacement for the durable orchestration snapshot.

Focused tests cover direct-child topology and independent presentation/execution, exchange routing/acknowledgement retry and snapshot reconciliation, stale snapshot revision handling, worktree artifact/guard enforcement, handoff behavior, launch cancellation/rollback, and EventHub replay-gap semantics.
