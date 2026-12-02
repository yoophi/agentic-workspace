---
type: workflow
title: 데스크톱·TUI 에이전트 세션 워크플로
description: 프로젝트 worktree에서 desktop 또는 terminal client가 Workbench bench를 선택하고 ACP agent run을 시작·재개·관찰·종료하는 경로를 설명한다.
tags: [desktop, tui, agent-run, acp, worktree, bench]
verified:
  - by: openwiki/0.9.0
    at: 2026-12-01T15:21:58.637Z
sources:
  - id: openwiki-source-75ffa485cdb7e64661b3ef14
    resource: repo://apps/agentic-workbench/src/app/App.tsx
  - id: openwiki-source-8a358b1e79c8aca3ee6fb9ff
    resource: repo://apps/agentic-workbench/src/entities/agent-run/api/agent-run-repository.ts
  - id: openwiki-source-2f25ecaac40d76d7417d67af
    resource: repo://apps/agentic-workbench/src/features/agent-run/model/agent-run-controller.ts
  - id: openwiki-source-fc294e10b61f40418053c073
    resource: repo://apps/agentic-workbench/src/features/agent-run/ui/agent-run-panel.tsx
  - id: openwiki-source-5d01fa8a116b76f11f12b4cf
    resource: repo://apps/agentic-workbench/src/features/agent-run/ui/agent-run-runtime-host.tsx
  - id: openwiki-source-c87952af51f0f76de5d48385
    resource: repo://apps/agentic-workbench/src/features/agent-run/ui/worktree-agent-run-area.tsx
  - id: openwiki-source-23536531ad375077c2182205
    resource: repo://apps/agentic-workbench/src/pages/project-worktree-session/ui/project-worktree-session-page.tsx
  - id: openwiki-source-b3ef5b63b57334deaa0c717d
    resource: repo://apps/aw-cli/src/main.rs
  - id: openwiki-source-5b1b145460d73fb91dcc913e
    resource: repo://apps/aw-tui/src/chat.rs
  - id: openwiki-source-889f74a4f5601155cf1c1aaa
    resource: repo://apps/aw-tui/src/launch.rs
  - id: openwiki-source-1f8180b1ccb5379ca8a02f59
    resource: repo://apps/aw-tui/src/lib.rs
  - id: openwiki-source-3aa3efb727f484c10a7ea63e
    resource: repo://crates/acp-agent-core/src/application/cancel_agent_run.rs
  - id: openwiki-source-6451524e3c487bcd3be58eef
    resource: repo://crates/acp-agent-core/src/application/start_agent_run.rs
  - id: openwiki-source-8d5918882c17db37a0263c13
    resource: repo://crates/acp-agent-core/src/infrastructure/acp/runner.rs
  - id: openwiki-source-aaf3bcb498a1d97edea90340
    resource: repo://crates/workbench-core/src/application/handlers/orchestration/mod.rs
  - id: openwiki-source-c5bce2e592692ffe48acd4e8
    resource: repo://crates/workbench-core/src/application/handlers/run/mod.rs
  - id: openwiki-source-d4b621ef82b1b49fe7be37f5
    resource: repo://crates/workbench-core/src/infrastructure/run/acp_run_engine.rs
  - id: openwiki-source-fc8c772eeed76c9dab7130b8
    resource: repo://crates/workbench-core/src/infrastructure/run/workbench_run_sink.rs
generated: { by: "openwiki/0.9.0", at: "2026-12-01T15:21:58.637Z" }
---

# 데스크톱·TUI 에이전트 세션 워크플로

Desktop UI와 `aw`/`aw-tui`는 화면 구현은 다르지만 같은 Workbench 서버 계약을 소비한다. 둘 다 **작업 디렉터리에 대응하는 bench** 안에서 run을 만들고, 서버가 ACP subprocess·세션 registry·이벤트 저널을 소유한다. 따라서 창을 닫거나 패널을 바꾸는 일은 agent process의 소유권 이전이 아니며, 클라이언트는 서버 이벤트를 투영하고 명령을 제출하는 역할이다. 서버/저장소의 경계와 신뢰성 모델은 [Workbench Server Seam](../architecture/workbench-server-seam.md) 및 [Workbench State and Reliability](../concepts/workbench-state-and-reliability.md)를 참고한다.

## 두 진입점과 worktree 범위

### Desktop

`App`은 프로젝트, worktree 목록, `/projects/:projectId/worktrees` 및 독립 창용 `/session/:projectId` route를 연결한다. session route는 URL의 worktree 경로로 shell을 먼저 만들고, 비동기 목록 조회는 경로 검증과 메타데이터 보강에 쓴다. 선택된 `ProjectWorktreeSessionPage`는 agent 영역과 Git/workspace 영역을 나란히 배치하고, `WorktreeAgentRunArea`가 해당 `worktree.path`로 orchestration workspace와 agent panel을 초기화·복구한다.

패널은 새 UUID `runId`와 `cwd = workingDirectory`, agent command/environment, permission mode, model/effort/context 옵션을 `start_agent_run`으로 제출한다. 재사용 모드에서 선택된 provider session이 있으면 `resumeSessionId`와 `resumeIfAvailable`도 보낸다. 이 UI는 로컬 프로세스를 시작하지 않는다. Tauri transport를 통해 서버의 `run.start` 계약을 호출하고, delivered `agent-run-event`와 replay snapshot을 controller에 적용한다.

### `aw`와 `aw-tui`

`aw --acp ...`는 `aw_tui::launch`로 위임한다. `aw-tui`는 descriptor (`--descriptor`, `AW_SERVER_DESCRIPTOR`, 또는 기본 데이터 디렉터리의 `server.json`)에서 owner endpoint를 읽어 같은 `SessionClient` 계약을 사용한다. 새 세션 picker는 서버에서 agent 목록을, saved picker는 provider별 saved session 목록을 가져와 `SessionStart::Fresh` 또는 `SessionStart::Resume`으로 시작한다. 이후에는 `run.replay`를 주기적으로 읽고 prompt 및 permission response를 서버에 보낸다.

직접 모드 `aw --acp <agent> [--new | --resume] [directory]`는 입력 디렉터리를 canonicalize한다. Git checkout이면 `git worktree list --porcelain -z`의 첫 worktree를 **project root**로 삼지만, 현재 checkout을 **cwd**로 유지한다. 즉 linked checkout은 primary checkout과 하나의 AW project를 공유하면서도 별도 bench를 사용한다. project가 아직 서버에 없으면 등록 lock 아래에서 등록한 뒤, `bench_for_directory(cwd)`로 그 checkout의 bench를 얻는다. 비-Git 디렉터리는 project와 cwd가 모두 그 디렉터리다.

## 시작·재개·제어의 서버 경로

서버의 `run.start`/`run.createSession` handler는 먼저 요청 principal과 `benchId`를 admission하고, agent command를 해석하며, caller-supplied 또는 서버 생성 run ID를 intent-first mutation으로 예약한다. 이미 journal history가 있거나 다른 bench가 claim한 run ID는 시작 전에 거절된다. 성공하면 bench별 `WorkbenchRunSink`와 함께 `AcpRunEngine`을 호출한다. engine은 registry에 run을 예약하고 background task를 연결한 뒤 ACP launcher를 실행한다. launch 실패는 `Error` event를 내고 run을 finish하며, session attach 실패는 commander를 abort한 후 finish한다.

ACP runner는 workspace를 만들고 agent command를 child process로 spawn한다. stdout은 JSON-RPC reader, stderr는 diagnostic event로 연결한다. `initialize` 뒤 agent의 HTTP MCP capability가 있을 때만 request의 MCP servers를 `session/new` 또는 `session/load` 경로에 주입한다. capability가 없으면 MCP setup을 건너뛴 diagnostic을 남긴다. 저장된 ACP session ID와 policy에 따라 load/resume을 시도하며, 새 세션 fallback이 허용된 경우 missing-session prompt에서 한 번 새 세션을 만들어 permission mode와 저장 record를 갱신한다. [ACP and MCP](../integrations/acp-and-mcp.md)는 이 protocol 경계를 더 설명한다.

```mermaid
sequenceDiagram
    participant Client as Desktop or aw-tui
    participant Server as Workbench server
    participant Bench as Bench services
    participant Engine as AcpRunEngine
    participant Registry as Session registry
    participant ACP as ACP agent process
    participant Journal as Event journal

    Client->>Server: bench for directory and run start or resume
    Server->>Bench: admit bench and reserve intent
    Bench->>Engine: start or create session
    Engine->>Registry: reserve run and attach task
    Engine->>ACP: spawn then initialize
    ACP-->>Engine: capabilities
    Engine->>ACP: session create or resume with MCP servers
    Engine->>Registry: attach live session
    ACP-->>Engine: lifecycle output tool permission events
    Engine->>Journal: publish sequenced run event
    Journal-->>Client: live delivery or replay
    Client->>Server: prompt steer cancel or permission response
    Server->>Engine: dispatch to active session
    Engine->>ACP: prompt cancellation or permission decision
    ACP-->>Engine: completion or exit
    Engine->>Journal: terminal lifecycle event
    Engine->>Registry: finish run and clean child tasks
```

*Desktop and terminal clients submit the same bench-scoped commands while the server owns ACP lifecycle and the sequenced event stream.*

`run.createSession` uses the idle launch intent: after initialization and registry attachment it emits `SessionCreated`, then waits for later prompts. Normal `run.start` submits the initial goal. Later `send_prompt` validates nonempty input and an active session; it is dispatched asynchronously and emits an error event if the provider dispatch fails. A queued prompt waits for the session's in-flight mutex, whereas a normal prompt fails while a prior turn is active. `cancelAndSend` cancels the active ACP request, waits up to the cancellation timeout for that mutex, then sends the replacement. The current ACP `steer_prompt` implementation explicitly reports that active-turn steering is unsupported, so clients should choose queue or cancel-and-send rather than treating steer acceptance as universal.

The engine reserves a work-gate turn for initial, sent, queued, steered, and cancel-and-send work. This reservation is held through the executing future (and, for queued work, while waiting its turn), preventing bench draining from admitting new work partway through shutdown. Permission-mode changes are applied to the live session without restarting it. Permission decisions are routed through the registry broker and are scoped to both run and permission ID; unknown/already-answered and cross-run answers are rejected with distinct fault classes.

## Event observation, replay, and permissions

`WorkbenchRunSink` serializes each domain event into the run stream, assigns its sequence under the journal lock, then delivers the same envelope to desktop subscribers. The envelope carries `runId`, `sequence`, `eventId`, `firstRetainedSequence`, stream metadata, and event body. First publication claims the run for the bench. `run.replay` permits the owning bench (including completed runs while retained), or a run bound to its orchestration workspace; a run owned by another bench is forbidden.

The desktop runtime host belongs to the workspace rather than an individual visual panel, so it can replay a run while a panel is unmounted. Its controller buffers live events during snapshot hydration, sorts and drains them afterwards, ignores duplicate sequence numbers, and marks a gap when sequence retention has cut away history. `aw-tui` similarly polls replay after its current sequence; on a replay gap it rebuilds its retained transcript and clears/reconstructs outstanding permission choices. Neither client should infer missing history as an agent state transition.

An ACP permission event may require a response. `aw-tui` queues those requests and exposes their options to the user; desktop invokes `respond_agent_permission`. A permission mode change is separate from resolving a particular request: it updates the live provider policy for subsequent approvals, while an explicit response supplies one selected option for a pending brokered request.

## Completion, cancellation, and operational failure handling

The ACP commander waits for the child. On an idle session, a failed/closed reader causes an error event and kills the child; on either exit path it aborts outstanding reader/stderr tasks and publishes `Completed`. Its abort path kills and waits for the child and aborts both reader tasks. The registry then finishes the run. Explicit cancellation emits a `Cancelled` lifecycle event even if the run was already unknown or terminated, allowing a client to clear closing UI deterministically.

`aw-tui` tracks every live run it opened, including one left by returning from a chat. On normal exit, Ctrl-C, terminal signals, or UI failure it attempts concurrent `run.cancel` cleanup for each recorded run before restoring terminal mode; cleanup errors are aggregated. In contrast, the desktop remains an observer when a panel unmounts; it does not implicitly terminate a backend-owned run unless the user issues cancel.

Useful operational checks are:

- If a desktop route names a missing worktree, it renders a fallback rather than starting a run. Validate the directory/worktree selection before investigating ACP.
- If `aw --acp` cannot find a descriptor, pass `--descriptor` or set `AW_SERVER_DESCRIPTOR`; direct mode also requires a configured server-side agent ID.
- Spawn, initialize, session-load, MCP capability, configuration, and stderr failures are surfaced as run diagnostics or error events. Preserve the replayable journal when diagnosing rather than relying only on transient UI output.
- A resume with `ResumeRequired` fails when the provider session no longer exists; `ResumeIfAvailable` can create a replacement session only at the defined fallback points.

## Change and test focus

Changes crossing this workflow should preserve bench ownership, worktree-to-bench mapping, and idempotent run identity before changing client affordances. Test the boundary that changed: direct CLI root selection and registration, TUI replay/permission rebuilding and shutdown cancellation, desktop hydration ordering/gap behavior, handler admission/duplicate-ID behavior, and runner cleanup/resume/MCP capability branches. Contract and verification guidance is collected in [Verification and Contracts](../testing/verification-and-contracts.md); multi-agent routing built on the same run stream is documented in [Orchestration and Agent Exchange](orchestration-and-agent-exchange.md).
