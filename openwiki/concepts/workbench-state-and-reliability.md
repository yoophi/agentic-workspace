---
type: reliability model
title: Workbench 상태·영속성·신뢰성 모델
description: Explains which Workbench state is durable in JSON or SQLite and which is limited to a server epoch, plus the recovery and retry guarantees at restart, interruption, and shutdown.
tags: [workbench, persistence, reliability, idempotency, orchestration, sqlite]
verified:
  - by: openwiki/0.9.0
    at: 2026-12-01T15:21:58.637Z
sources:
  - id: openwiki-source-64a7ce12e150e6be6eaba77a
    resource: repo://crates/workbench-core/src/application/bench_service.rs
  - id: openwiki-source-cf7ae3d362e21550faa1b268
    resource: repo://crates/workbench-core/src/application/epoch_idempotency.rs
  - id: openwiki-source-782d3d31bc5cd56adc214650
    resource: repo://crates/workbench-core/src/application/idempotency.rs
  - id: openwiki-source-25f71c945511042ebf1ce31c
    resource: repo://crates/workbench-core/src/application/intent_first.rs
  - id: openwiki-source-d9d8b43c9b387163f31f429b
    resource: repo://crates/workbench-core/src/application/orchestration/runtime.rs
  - id: openwiki-source-d4a490aefb6860d33e1e737c
    resource: repo://crates/workbench-core/src/application/reconcilers/mod.rs
  - id: openwiki-source-4eef58fa092ee55181fb9c51
    resource: repo://crates/workbench-core/src/application/work_gate.rs
  - id: openwiki-source-f20471b5482fef5bab533edd
    resource: repo://crates/workbench-core/src/application/workbench_runtime.rs
  - id: openwiki-source-0628cdad6f8bad302f701ad0
    resource: repo://crates/workbench-core/src/infrastructure/bench/in_memory_bench_registry.rs
  - id: openwiki-source-a6178eedf4c0e6855854fbde
    resource: repo://crates/workbench-core/src/infrastructure/data_paths.rs
  - id: openwiki-source-7a101a9124bc1df644e3bef5
    resource: repo://crates/workbench-core/src/infrastructure/event_hub/mod.rs
  - id: openwiki-source-21d3d35dff513d129d9ffb76
    resource: repo://crates/workbench-core/src/infrastructure/fs/orchestration_store.rs
  - id: openwiki-source-390ea0c2866ac12d93fd5361
    resource: repo://crates/workbench-core/src/infrastructure/json_store.rs
  - id: openwiki-source-c9073b7013efc9dc63945947
    resource: repo://crates/workbench-core/src/infrastructure/sqlite_ledger.rs
  - id: openwiki-source-450f6c29a5ef6bcce51ea145
    resource: repo://crates/workbench-core/src/infrastructure/storage_coordinator.rs
  - id: openwiki-source-3fa87acead0d362e6b3e8759
    resource: repo://crates/workbench-core/src/ports/operation_ledger.rs
  - id: openwiki-source-79ed1cec310a63fba0a4b6f1
    resource: repo://crates/workbench-core/tests/restart_retry.rs
  - id: openwiki-source-87c4e7a63abd55310add58a9
    resource: repo://crates/workbench-core/tests/retention_resubscribe.rs
generated: { by: "openwiki/0.9.0", at: "2026-12-01T15:21:58.637Z" }
---

# Workbench 상태·영속성·신뢰성 모델

Workbench는 모든 상태를 하나의 데이터베이스에 넣지 않는다. 사용자에게 보이는 프로젝트 설정과 orchestration 작업 영역은 JSON 스냅샷으로, 변경 명령의 의도·확정 결과·aggregate revision은 SQLite operation ledger로, 현재 열려 있는 bench·run·교환 전달의 진행 상태와 이벤트 저널은 프로세스 메모리로 소유한다. 따라서 **재시작 후에도 남는 것은 JSON/ledger뿐**이며, 열린 bench나 실행 중인 run을 되살려 계속 실행하지 않는다.

이 페이지는 서버 경계와 종료 순서는 [Workbench Server Seam](../architecture/workbench-server-seam.md), 운영 종료 절차는 [Server Lifecycle](../operations/server-lifecycle.md), 데스크톱 세션의 사용자 흐름은 [Desktop Agent Session](../workflows/desktop-agent-session.md), orchestration의 agent 교환은 [Orchestration and Agent Exchange](../workflows/orchestration-and-agent-exchange.md)에서 보완한다.

## 수명과 소유 경계

```mermaid
flowchart TD
    Client["Desktop or agent command"] --> Gate["WorkGate reservations"]
    Client --> Bench["In-memory bench registry"]
    Client --> Epoch["Epoch idempotency"]
    Client --> Mutation["Intent-first mutation"]
    Mutation --> Json["JSON aggregates and orchestration snapshot"]
    Mutation --> Ledger["SQLite WAL operation ledger"]
    Bench --> Runs["In-memory run engine and exchange workspace"]
    Runs --> Hub["In-memory event hub journals"]
    Orch["Orchestration runtime"] --> OrchestrationJson["orchestration-sessions.json"]
    Orch --> Gate
    Restart["Process restart"] -. preserves .-> Json
    Restart -. preserves .-> Ledger
    Restart -. discards .-> Bench
    Restart -. discards .-> Epoch
    Restart -. discards .-> Runs
    Restart -. discards .-> Hub
```

*지속 JSON/ledger와 서버 epoch에만 존재하는 bench, run, 이벤트, 멱등성 상태의 경계를 나타낸다.*

| State owner | Durable representation | Lifetime and consequence |
| --- | --- | --- |
| Project, saved prompt, goal, and agent-run settings aggregates | `projects.json`, `saved-prompts.json`, `goals.json`, and `agent-run-settings.json` under the app-data directory | JSON is the aggregate’s current value, not the command ledger. Each aggregate has its own coordinator lock and cached revision. Writes use a temporary file, `.bak`, and rename; a typed corrupt primary can be restored from the backup under that aggregate lock. |
| Git worktree mutation | Git repository/worktree plus an operation-ledger aggregate named from the canonical repository root | There is no JSON worktree aggregate. The coordinator serializes worktree mutations per canonical repository; the ledger records the intent/recovery evidence. |
| Intent-first command record and aggregate revision | `workbench/ledger.sqlite` | One SQLite connection, protected by a mutex, uses WAL mode. A row moves `pending` to `applied`, `failed`, or `unknown`; `complete` increments the aggregate revision in the same transaction. |
| Orchestration workspace, tasks, commands, and coordinator notifications | `orchestration-sessions.json` | The snapshot is an independently durable JSON repository with atomic write and backup recovery. It can describe work to reconcile, but it is not a durable run process or an event journal. |
| Bench ownership/admission, live runs, agent exchange workspace, launch tokens, gate reservations, and epoch idempotency | Memory only | A new `WorkbenchRuntime` creates a new bench registry, engine state, gate, and idempotency table. Pre-restart bench IDs cannot be used to resume commands. |
| Event streams and replay buffers | Memory only in `EventHub` | A new epoch UUID is created at bootstrap. Stream sequence numbers and retained journals are scoped to that epoch and are bounded; clients must treat a gap or an epoch change as requiring state refresh. |

`DataPaths` deliberately places the SQLite ledger in `<app-data>/workbench/ledger.sqlite`, rather than in a user project directory. The JSON aggregate paths remain directly under the application-data directory. This separation means a project/worktree is not made into an implicit database for server bookkeeping.

## Durable mutation protocol: JSON value versus SQLite evidence

For ledger-backed mutations, the intent-first runner requires an idempotency key, fingerprints normalized input, and first checks the ledger key namespace: principal kind, operation, contract revision, and key. If there is no prior record, it commits a `pending` row **before** the side effect. Within the aggregate lock it checks `expectedRevision` where supported, applies the JSON or Git side effect, then calls `complete`. `complete` marks the ledger row `applied`, stores the response, and increments that aggregate’s revision atomically.

This ordering is why the ledger and JSON must not be conflated:

- The JSON file answers “what is the current aggregate?”; it may be successfully written while its ledger row is still `pending`.
- The SQLite ledger answers “which keyed command was attempted, what was its terminal outcome, and which revision was committed?” It supplies idempotent replay and crash reconciliation, not the aggregate content itself.
- A `pending` resource reservation is exclusive for the same aggregate/resource. Terminal `applied`, `failed`, and `unknown` rows release that reservation while retaining their evidence.
- A response that was saved but whose ledger completion failed is reported as `outcome: unknown`, rather than as not applied. The row stays `pending`, so a same-key retry does not execute the side effect a second time.

For a matching durable key, `applied` replays the stored successful response and `failed` replays the stored fault. A different payload conflicts. `pending` produces a retryable unknown/in-flight conflict; `unknown` produces a non-retryable unknown conflict. These are command-level guarantees for ledger-backed mutations, not a statement that every in-memory command survives a restart.

### Retention is exactly 24 hours for terminal results

`applied` and `failed` ledger records receive an expiry of 24 hours. Bootstrap performs expiry GC, and the mutation runner also periodically attempts it. GC removes only expired `applied`/`failed` result rows: it does **not** remove `pending`, `unknown`, or `aggregate_revision`. Thus “24-hour result retention” means the stored replay result/fault may disappear after that window; it does not mean that all operational evidence disappears after 24 hours, nor that a pending uncertainty is discarded.

## Crash and restart reconciliation

Bootstrap creates directories, opens and migrates the ledger, runs expiry GC, initializes JSON repositories and their revision cache from the ledger, creates a new event epoch and in-memory services, then reconciles pending ledger rows. A reconciler checks evidence of a prior side effect—for example, a created JSON item with the reserved ID, an absent deleted item, or Git worktree terminal state. It returns a result only when it can establish that the effect happened. The ledger then closes the row as `applied`; otherwise it closes it as `unknown`.

Crucially, pending reconciliation **does not automatically run the original command again**. It performs a verdict over existing evidence only. An unregistered operation such as an upsert/update also has no reconciler and becomes `unknown`. This protects against duplicate side effects after a crash, at the cost of surfacing an ambiguity that a caller or operator must resolve from state rather than blindly retrying the key.

Typical outcomes are:

1. A crash after `pending` but before the side effect leaves no supporting aggregate evidence. On the next bootstrap it becomes `unknown`; the same key remains blocked and the original operation is not re-executed.
2. A crash after a JSON save (or a ledger completion failure after that save) leaves supporting evidence. A registered reconciler can mark the row `applied`, increment its revision, and allow a same-key request to replay the recovered stored result without creating a duplicate.
3. If the process is still alive and a validation or pre-side-effect failure occurs, the runner records `failed` where possible and a same key replays that failure.

JSON backup recovery is a separate integrity mechanism, not ledger reconciliation. The aggregate coordinator serializes reads, writes, and recovery for each aggregate; on a typed-corrupt primary it restores the previous `.bak` once and retries the operation. The orchestration JSON repository likewise uses a temp file, backup, rename, and directory sync, but its repository transaction boundary protects orchestration read-modify-write operations rather than turning its snapshot into the operation ledger.

## Bench-scoped reliability is intentionally ephemeral

A bench is an in-memory, principal-owned workspace. Closing it transitions it to `Closing`, waits for admitted operations, cancels its owned runs, removes exchange state, executes close hooks, evicts bench/exchange streams, drops epoch idempotency records, and finally removes the registry entry. New admissions after `Closing` are rejected. On server shutdown, all open benches are closed with the same cleanup intent.

Epoch idempotency protects in-memory commands such as bench/run control and exchanges only while the bench and server epoch exist:

- Its key includes the principal subject, operation, idempotency key, and a scope. Desktop bench commands use a bench scope; agent commands get a per-run scope under that bench; `bench.open` uses a subject scope before there is a bench.
- Concurrent requests with the same key serialize; only a successful execution is recorded. The matching retry returns the saved reply, while the same key with another payload conflicts.
- Per scope, recent complete replies are bounded. When a reply is demoted to a fingerprint-only summary, a matching retry returns `conflict` with `outcome: applied` instead of executing again. When the summary capacity is exhausted, new commands are rejected rather than weakening the no-duplicate guarantee.
- Closing a bench drops its bench and nested run scopes. Restarting drops the entire `EpochIdempotency` instance together with the bench registry. A retry targeting the old bench/run therefore normally gets `notFound`; it cannot use the old key to recreate an effect. A `bench.open` retry after restart is different: its subject-scoped memory record is gone, so it opens a new bench with a new ID.

This is a **within-live-bench, within-process-epoch** idempotency guarantee—not a 24-hour durable replay guarantee and not a cross-restart run-resumption facility.

## Runs, events, orchestration, and stopping

`WorkGate` is the live-work coordinator. It keeps server state (`Serving`, draining, `Stopping`), accepted calls, prompt turns, exchange deliveries, task-start tickets, and notification attempts under one short mutex; reservations are RAII guards, so normal completion, error, cancellation, or dropped futures release them. A stop transition is permitted only when reservations and derived durable/in-memory activity are clear; after `Stopping`, new reservations are refused. This is a liveness/safe-shutdown mechanism, not persistence.

The gate also makes one exchange delivery consumable only once within the live process and prevents a cancellation race between rejection confirmation and delivery. That consumption set is cleared with the bench and disappears at restart. It should therefore not be interpreted as a durable inbox exactly-once record.

`EventHub` assigns the bootstrap epoch to every envelope and retains bounded per-stream journals (default capacities: 512 for run and exchange streams, 256 for orchestration streams). Terminal run retention and tombstones are also bounded. A subscription cursor outside the retained range, or an evicted stream, receives a gap rather than silently incomplete replay. Because the hub is memory-only, a restart creates a new epoch and no prior event replay exists; clients should refresh from query/snapshot operations.

Orchestration is mixed by design: `orchestration-sessions.json` persists workspace topology, task state, command/outbox state, and notifications, while its scheduler holds, launch tokens, in-flight mappings, worker runs, and notification retry scheduling are memory-only. `orchestration.recover` is an explicit operation for a bound bench: it snapshots the durable session, checks which recorded runs are currently owned and alive, reconciles runtime task state and scheduler slots, reconciles pending commands, reclaims orphaned notification dispatches, and starts a notification pass. It does not resurrect a pre-restart bench or its old run engine state. If a bench closes, the close hook releases the orchestration binding so the durable workspace can later be bound and recovered by another bench.

## Operational guidance and verification targets

- Back up the application-data directory as a unit when preserving server state: JSON snapshots and `workbench/ledger.sqlite` have distinct roles. Do not copy a JSON aggregate alone and expect idempotency/revision history to match it.
- Investigate nonzero `unknown` ledger operations rather than reusing their idempotency keys. They intentionally represent an effect whose status could not be proven during recovery.
- Treat a restart as loss of all active desktop/run session context. Re-open a bench, start/bind live runs, and use orchestration recovery only after a current bench is available.
- Design event consumers to persist their own UI state or refetch it after an epoch change, `RetentionExceeded`, or `Evicted` gap; the hub is a bounded transport journal, not an audit log.
- When changing these boundaries, exercise the focused crash-point tests, durable retry tests, epoch-idempotency tests, retention resubscribe tests, and orchestration liveness/recovery tests described in [Verification and Contracts](../testing/verification-and-contracts.md).
