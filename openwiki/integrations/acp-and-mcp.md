---
type: runtime-integration
title: ACP 런타임과 MCP 통합
description: 공유 ACP 실행 코어가 앱별 포트와 configurable agent catalog를 통해 에이전트를 실행하는 방식, 그리고 Workbench host가 run-scoped MCP capability로 UI·교환·오케스트레이션 도구를 제한하는 방식을 설명한다.
tags: [acp, mcp, agent-runtime, workbench, capabilities]
verified:
  - by: openwiki/0.9.0
    at: 2026-12-01T15:21:58.637Z
sources:
  - id: openwiki-source-cedfa61eb4b98a95239f664c
    resource: repo://apps/hushline/src-tauri/src/adapters/agent.rs
  - id: openwiki-source-6451524e3c487bcd3be58eef
    resource: repo://crates/acp-agent-core/src/application/start_agent_run.rs
  - id: openwiki-source-b92956c59034c9c0aff6a7ef
    resource: repo://crates/acp-agent-core/src/domain/run.rs
  - id: openwiki-source-8d5918882c17db37a0263c13
    resource: repo://crates/acp-agent-core/src/infrastructure/acp/runner.rs
  - id: openwiki-source-74cf7c746df4b2e60f984cec
    resource: repo://crates/acp-agent-core/src/infrastructure/agent_catalog.rs
  - id: openwiki-source-17d651338d7d326b26562b95
    resource: repo://crates/acp-agent-core/src/infrastructure/noop_acp_session_store.rs
  - id: openwiki-source-8dd860634171a1d476b7f8e7
    resource: repo://crates/acp-agent-core/src/ports/acp_session_store.rs
  - id: openwiki-source-24e7ab9df30b230a84cb3deb
    resource: repo://crates/acp-agent-core/src/ports/event_sink.rs
  - id: openwiki-source-cd28c5246bb7fbefe9fc90d7
    resource: repo://crates/acp-agent-core/src/ports/session_launcher.rs
  - id: openwiki-source-ea26ea0bb7fe638d747637f0
    resource: repo://crates/acp-agent-core/src/ports/session_registry.rs
  - id: openwiki-source-d6452cd3ff7d29570452f547
    resource: repo://crates/workbench-host/src/assembly.rs
  - id: openwiki-source-59226c16cdc453e5fd66c3db
    resource: repo://crates/workbench-host/src/launch.rs
  - id: openwiki-source-a8ab56ec8a240c43b2a3f3a5
    resource: repo://crates/workbench-host/src/mcp/agent_exchange_tool.rs
  - id: openwiki-source-c10d4260c5c32db5160715b1
    resource: repo://crates/workbench-host/src/mcp/capability_registry.rs
  - id: openwiki-source-d974846891959ccc7114f09d
    resource: repo://crates/workbench-host/src/mcp/mod.rs
  - id: openwiki-source-b444a8424f9bc7b6e0c0e240
    resource: repo://crates/workbench-host/src/mcp/orchestration_tool.rs
  - id: openwiki-source-f0dc0c3a07a4f577558cd1af
    resource: repo://packages/agent-client/src/repository.ts
  - id: openwiki-source-fe840320e7cdefc09bb60d3e
    resource: repo://packages/agent-client/src/types.ts
generated: { by: "openwiki/0.9.0", at: "2026-12-01T15:21:58.637Z" }
---

# ACP 런타임과 MCP 통합

이 통합에는 서로 다른 두 경계가 있다. `acp-agent-core`는 ACP subprocess와 세션을 실행하는 공유 코어이고, 앱은 포트를 구현하여 이벤트 전달·실행 중 세션 보관·영속을 선택한다. 반면 Workbench host의 MCP 서버는 localhost HTTP endpoint를 각 **run**에 발급한 capability로 보호하고, 그 capability를 Workbench의 agent principal로 변환하여 세션 UI 제어, 에이전트 교환, 역할별 orchestration을 수행한다. 이는 Tauri 전용 ACP 계약과 별도의 server/client seam이라는 [공유 코드와 보조 앱](../concepts/shared-code-and-apps.md)의 구분을 구체화한다.

## 책임과 포트 경계

`StartAgentRunUseCase`는 run ID를 만들거나 요청의 ID를 사용하고, registry에 먼저 예약한 뒤 background task와 handle을 붙인다. 그 task만 `SessionLauncher`를 호출하고, 성공하면 session을 attach한 다음 commander를 끝까지 drive한다. launcher 오류는 `RunEvent::Error`를 내고 run을 정리하며, attach 실패는 commander를 abort한 후 정리한다. 따라서 command handler가 subprocess 수명이나 cleanup을 직접 소유하지 않는다.

공유 코어는 다음 앱별 조립 지점을 포트로 분리한다.

- `SessionRegistry`는 중복 ID와 선택적 동시 실행 한도를 검사하고, run handle·활성 session·소유자 및 취소/종료 수명을 보관한다. 기본 `AppState`는 종료 또는 취소 때 owner와 run별 permission waiter도 제거한다.
- `SessionLauncher`는 외부 setup, 즉 ACP subprocess spawn, ACP initialize/session 생성 및 commander 생성을 책임진다. `AcpAgentRunner`가 이 포트의 production 구현이다.
- `RunEventSink`는 core가 만든 lifecycle, 메시지, tool, permission, diagnostic 및 error event를 어느 UI/transport로 보낼지 결정한다.
- `AcpSessionStore`는 ACP session record의 기록, 검색, 목록 및 삭제를 추상화한다. 즉 세션 재개 정책은 core의 request/session 흐름에 있으나 저장 매체와 보존 정책은 앱이 정한다.

이 분리는 unit test에서 fake registry/launcher/sink를 주입하여 예약, 실패 정리 및 start gate를 검증할 수 있게 한다. `RunCommander`는 consume-by-value API로 `run_to_completion` 또는 `abort` 중 정확히 하나만 await하도록 만들어, 성공 drive와 조기 teardown을 섞지 않는다.

## ACP 실행, 카탈로그, 설정 주입

`AgentRunRequest`는 `goal`, `agentId`, optional `cwd`·`agentCommand`, model/effort/context/permission/resume 설정, 그리고 이미 병합된 `agentEnv`와 run-scoped `mcpServers`를 담는 camelCase 계약이다. `@yoophi/agent-client`는 같은 request/event 타입으로 Tauri `invoke` command를 호출하고 `agent-run-event`를 구독한다. 이 패키지는 브라우저 HTTP client가 아니라 Tauri adapter가 제공하는 ACP run 제어 래퍼다.

`ConfigurableAgentCatalog::from_env()`는 `ACP_AGENT_CATALOG_PATH`가 가리키는 JSON 배열을 읽는다. 파일을 읽지 못하거나 JSON이 잘못되었거나 비어 있으면 static catalog로 fallback한다. runner는 request의 비어 있지 않은 `agentCommand`를 우선하고, 없으면 catalog에서 `agentId`의 command를 찾는다. command는 shell words로 분해되어 workspace를 current directory로 하는 subprocess로 spawn된다. `agentEnv`의 값은 자식에게 주입되며, 사용자 `PATH`가 있으면 로그인 shell에서 보강한 PATH 뒤에 결합된다. Kiro처럼 ACP config option 대신 CLI flag를 요구하는 provider만 model/effort를 기동 인자로 받고, 나머지는 session configuration으로 적용한다.

runner는 subprocess stdio 위에서 ACP initialize를 수행한다. provider가 HTTP MCP capability를 광고한 경우에만 request의 `mcpServers`를 `session/new` 또는 session load에 전달한다. 지원하지 않으면 MCP 설정을 생략하고 diagnostic event를 내므로, MCP 주입 자체가 provider 지원을 강제하지 않는다. stdout ACP event와 stderr diagnostic은 sink로 전달된다.

### 시작과 후속 prompt의 수명

초기 prompt run은 session attach 뒤 commander가 prompt를 제출하고 process 종료까지 기다린다. session은 한 번에 하나의 prompt만 실행할 수 있으며, busy 상태에서 일반 prompt는 실패한다. `SendPromptUseCase`는 빈 prompt와 활성 session 부재를 즉시 거절하지만, 실제 전송은 task로 실행하고 실패를 `RunEvent::Error`로 sink에 기록한다. permission mode 변경은 활성 session에 즉시 적용하므로 다음 approval 정책에 반영되며, 실패는 호출자에게 반환된다.

선택적인 start gate는 run을 registry에 예약하고 취소 가능하게 만든 뒤 launcher 호출을 지연한다. gate sender가 신호 없이 drop되면 subprocess를 시작하지 않고 run을 끝낸다. 취소 요청은 이미 종료된 ID에도 `Cancelled` lifecycle event를 내어 UI가 closing 상태를 해제할 수 있게 한다.

## Hushline: 얇은 Tauri adapter와 비영속 세션

Hushline의 `start_agent_run` command는 빈 goal을 거부하고, `cwd`가 사용자 home 아래의 절대 경로이며 `..`를 포함하지 않는지 확인한다. 그 뒤 창 label을 run owner로 사용하고 `ConfigurableAgentCatalog`, shared `AppState`, permission broker, `AcpAgentRunner`를 조립해 use case에 위임한다. `HushlineAgentSink`는 `RunEventEnvelope`를 단일 `agent-run-event` 채널로 emit한다. prompt, cancel 및 permission response는 owner window가 일치하는지 다시 확인한다.

중요하게도 Hushline은 `NoopAcpSessionStore`를 `AcpAgentRunner`에 넣는다. 이 store는 record를 성공으로 처리하지만 검색은 `None`, 목록은 빈 배열, clear는 `false`를 반환한다. 따라서 Hushline은 ACP session 재개용 record를 보존하지 않는다. 문서/대화 로그를 별도 JSON command로 저장하는 것과 ACP session store를 혼동하면 안 된다. 영속 재개가 필요한 다른 앱은 같은 core port에 실제 store를 연결해야 한다.

## Workbench MCP: 실행 연결과 capability

Workbench assembly는 runtime을 bootstrap할 때 `McpLaunchDecorator`를 `RunLaunchDecorator`로 설치하고, 그 뒤 loopback의 임의 포트에 MCP 서버를 시작해 decorator에 bind한다. 각 `run.start`는 decorator가 만든 URL, bearer token, run ID를 `AW_MCP_URL`, `AW_MCP_TOKEN`, `AW_MCP_RUN_ID` 환경변수와 HTTP MCP server config로 request에 넣고, agent goal 앞에 도구 사용 안내를 붙인다. run이 끝나거나 취소되어 core가 decorator의 `revoke_run`을 호출하면 해당 run의 token들이 폐기된다.

```mermaid
sequenceDiagram
  participant Core as ACP core
  participant Decorator as MCP launch decorator
  participant Runner as ACP subprocess runner
  participant Agent as ACP agent
  participant Mcp as localhost MCP server
  participant Runtime as Workbench runtime
  Core->>Decorator: decorate run request
  Decorator->>Mcp: issue capability for run
  Decorator->>Runner: env server config and instructions
  Runner->>Agent: spawn then initialize ACP
  Runner->>Agent: session new with HTTP MCP config
  Agent->>Mcp: tools call with bearer capability
  Mcp->>Runtime: call as authenticated agent run
  Runtime-->>Mcp: scoped tool result
  Mcp-->>Agent: JSON RPC response
  Core->>Decorator: revoke run on terminal cleanup
  Decorator->>Mcp: revoke run capability
```

*이 순서는 ACP subprocess에 MCP 연결을 주입하고, capability의 발급·사용·폐기를 run 수명에 맞추는 흐름을 보여 준다.*

### 보안 불변식: raw run ID는 권한이 아니다

**MCP 권한은 raw run ID가 아니라 run-scoped capability principal에 결합된다.** `CapabilityRegistry`는 예측 불가능한 `awcap_…` token을 `CapabilityPrincipal { run_id }`로 해석하며, raw `run_id` 자체는 token으로 resolve되지 않는다. `initialize` 이외의 요청에는 Bearer token이 필요하고, 알 수 없거나 폐기된 token은 unauthorized가 된다. Origin도 별도로 검사한다.

도구의 `runId` 인자는 인증 수단이 아니라 capability principal과 일치해야 하는 대상 검증 값이다. title 변경과 agent exchange handler는 요청한 ID가 principal의 run ID와 다르면 거절하고, 실제 `WorkbenchRuntime::call`도 `AuthenticatedPrincipal::agent(principal.run_id)`로 수행한다. 따라서 다른 run ID를 인자에 넣어 UI 제목을 바꾸거나 peer exchange를 가장할 수 없다. capability token에 coordinator/child 역할을 싣지 않는 것도 의도적이다. `tools/list`는 요청 시 runtime에서 현재 역할을 조회해 coordinator 또는 child 도구 집합만 추가하고, handler와 runtime이 권한·상태 전이를 최종 판정한다.

## MCP 도구의 범위와 실패 의미

MCP server는 `/mcp`에서 JSON-RPC `initialize`, `tools/list`, `tools/call`만 제공하고 tools capability를 광고한다. 기본 도구는 현재 session의 `set_window_title`, 같은 창의 peer 조회, peer로의 `send`/`queue`/`draft` 메시지 전송, 전송 상태 조회다. orchestration 역할이 있으면 coordinator는 child task 생성·배정·대기·수집·중단/취소/재시도/재배정을, child는 자기 task 조회와 progress/result/blocked/input/parent-message 보고 도구를 받는다. MCP는 파일 편집, Git, permission approval, source 읽기 API가 아니다.

수락된 `tools/call`은 agent connection과 분리된 server-owned task로 실행된다. 따라서 연결이 끊겨도 효과와 idempotency 기록이 완료될 수 있으며, shutdown은 이 detached call들을 drain한다. server가 draining이면 새 call은 `SERVICE_UNAVAILABLE`으로 거절된다. orchestration handler는 Workbench fault의 `draining`, `unavailable`, `forbidden` 같은 entry fault를 구조화된 도구 오류로 보존해 agent가 재시도 가능한 운영 상태와 내부 오류를 구별할 수 있게 한다.

## 운영 및 변경 검증

- 환경에서 agent 목록을 바꾸려면 `ACP_AGENT_CATALOG_PATH`의 비어 있지 않은 유효 JSON과 command의 실행 가능성을 확인한다. 동시 실행 상한은 양의 정수 `ACP_MAX_RUNS`(legacy `ACP_WORKBENCH_MAX_RUNS`)로 설정할 수 있으며, 한도 또는 duplicate run ID는 예약 단계에서 실패한다.
- MCP가 준비되기 전에 run decoration을 시도하면 `MCP server is not ready.`로 실패한다. host는 runtime → MCP → HTTP/WS adapter 순으로 조립하며, HTTP adapter가 시작하지 못해도 runtime과 MCP는 계속 사용할 수 있다.
- ACP/포트 변경은 `start_agent_run`의 launch failure, attach failure, gate-open/drop test와 prompt/permission/cancel use-case test를 먼저 확인한다. Hushline 변경에는 `cwd` boundary와 window-owner test, `@yoophi/agent-client`의 command/event contract test를 더한다.
- MCP 변경은 capability가 raw run ID를 허용하지 않는 test, revoked token의 무효화, injection test, 인증되지 않은 요청, role-specific tool list 및 structured entry-fault test를 회귀시킨다. 새 도구는 instruction text, schema, principal/run-ID 검증, Workbench operation authorization을 함께 추가해야 하며 MCP handler만으로 권한을 결정해서는 안 된다.
