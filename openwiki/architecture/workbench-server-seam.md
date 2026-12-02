---
type: architecture boundary
title: Workbench Server–Client Seam
description: The operation contract and adapters that let the desktop use a loopback HTTP/WebSocket Workbench server while preserving the embedded compatibility path.
tags: [workbench, client-server, transport, desktop, websocket]
verified:
  - by: openwiki/0.9.0
    at: 2026-12-01T15:21:58.637Z
sources:
  - id: openwiki-source-b59370bde8f7babc87223461
    resource: repo://apps/agentic-workbench/src-tauri/src/inbound/compat_parity_tests.rs
  - id: openwiki-source-8a52dfea4b06336eeddb73c0
    resource: repo://apps/agentic-workbench/src-tauri/src/inbound/tauri_commands.rs
  - id: openwiki-source-e430a07abd55a5578ea4e771
    resource: repo://apps/agentic-workbench/src-tauri/src/inbound/workbench_compat.rs
  - id: openwiki-source-b57d348d0a23d68ae8754290
    resource: repo://apps/agentic-workbench/src-tauri/src/infrastructure/tauri_desktop_bridge.rs
  - id: openwiki-source-08b1d49fa5b171c516553c9c
    resource: repo://apps/agentic-workbench/src/app/bootstrap-transport.ts
  - id: openwiki-source-4f93f855af7136634cecdf5f
    resource: repo://apps/agentic-workbench/src/shared/api/transport/command-table.parity.test.ts
  - id: openwiki-source-d8a4d54fd82a3ebbb6ba7b35
    resource: repo://apps/agentic-workbench/src/shared/api/transport/http-transport.test.ts
  - id: openwiki-source-c488e4205c29e6f077086e11
    resource: repo://apps/agentic-workbench/src/shared/api/transport/http-transport.ts
  - id: openwiki-source-d6452cd3ff7d29570452f547
    resource: repo://crates/workbench-host/src/assembly.rs
  - id: openwiki-source-5f7ec8c9909a66122af13ada
    resource: repo://crates/workbench-protocol/openapi/workbench.openapi.json
  - id: openwiki-source-f837d24606fffd4ae5d1f80d
    resource: repo://crates/workbench-server/src/auth.rs
  - id: openwiki-source-b7ebc6bbcf4d1701a2d7ae0b
    resource: repo://crates/workbench-server/src/lib.rs
  - id: openwiki-source-b9176d7bac849b4f78cf1d14
    resource: repo://crates/workbench-server/src/origin.rs
  - id: openwiki-source-dba655f21ccb15c0d2e32652
    resource: repo://crates/workbench-server/src/routes/calls.rs
  - id: openwiki-source-c605f391239938489def630f
    resource: repo://crates/workbench-server/src/routes/events.rs
  - id: openwiki-source-9a19ded19daae7f04e44f037
    resource: repo://crates/workbench-server/src/routes/handshake.rs
  - id: openwiki-source-60b6b2fcd7e015c157b75ecc
    resource: repo://crates/workbench-server/src/tickets.rs
  - id: openwiki-source-11674d30ca8b29c14b5b66ca
    resource: repo://packages/workbench-client/src/call-client.ts
  - id: openwiki-source-44e278e1934e35cff8cb49bd
    resource: repo://packages/workbench-client/src/connection.ts
  - id: openwiki-source-39d440a994d3b9e306a39245
    resource: repo://packages/workbench-client/src/event-client.ts
  - id: openwiki-source-f16be684f05260b0e47c66c2
    resource: repo://packages/workbench-client/src/operation-map.ts
generated: { by: "openwiki/0.9.0", at: "2026-12-01T15:21:58.637Z" }
---

# Workbench 서버·클라이언트 경계

Workbench의 업무 경계는 `Workbench.call`/`Workbench.events` 계약이다. 데스크톱 화면은 오래된 Tauri command 모양을 계속 호출하지만, 기본 경로에서는 그것을 typed operation으로 변환하여 루프백 HTTP와 WebSocket으로 보낸다. HTTP 어댑터는 런타임을 직접 알지 않고 `Workbench` 계약만 호출하므로, embedded 앱과 독립 외부 서버는 같은 host 조립과 wire 계약을 공유한다. 계약의 생성 산출물은 [`workbench.openapi.json`](../../crates/workbench-protocol/openapi/workbench.openapi.json)이며, TypeScript 클라이언트는 생성 타입을 해석해 operation별 input/output 짝을 강제한다.

이 페이지는 [System Boundaries](system-boundaries.md), [Server Lifecycle](../operations/server-lifecycle.md), [Verification and Contracts](../testing/verification-and-contracts.md), 그리고 [Desktop Agent Session](../workflows/desktop-agent-session.md)의 transport 측 경계이다.

## 소유권과 변경 단위

| 계층 | 책임 | 안전하게 변경할 때 지킬 것 |
| --- | --- | --- |
| `workbench-protocol` | operation registry, `CallRequest`/reply/fault 및 event DTO/OpenAPI의 정본 | 새 operation은 registry와 OpenAPI, generated client type을 함께 바꾼다. 화면 command 이름을 API로 만들지 않는다. |
| `workbench-server` | loopback HTTP/WS inbound adapter, 인증·origin·ticket·drain 경계 | route는 `Workbench`만 호출한다. 업무 상태나 데스크톱 창 상태를 route에 넣지 않는다. |
| `workbench-host` | runtime, MCP, HTTP adapter를 순서대로 조립하고 종료 순서를 소유 | embedded와 독립 서버가 같은 `assemble`을 쓴다. HTTP 실패가 runtime/MCP를 자동으로 무효화하지는 않는다. |
| `packages/workbench-client` | handshake/자격증명 갱신, typed call retry 판정, ticket 기반 event 복구 | mutation의 결과 미상과 query 재시도를 혼동하지 않고 epoch 경계를 보존한다. |
| 데스크톱 transport | legacy command를 operation으로 번역하고 창 bench 및 화면 event를 연결 | `COMMANDS`와 Rust compat의 의미·결과·오류를 함께 유지한다. |

`HostAssembly`는 runtime과 MCP를 먼저 만들고 HTTP를 마지막에 시작한다. HTTP 시작 오류는 `http_start_error`로 보존되고 runtime/MCP는 계속 사용할 수 있다. 반대로 정상 종료는 새 수락을 닫고, 열린 bench를 닫아 run/권한 대기를 정리한 뒤 HTTP drain과 MCP drain을 수행한다. 외부 서버에는 `NoopDesktopBridge`가 쓰이므로 서버는 창 삽입 전달을 알지 못한다.

## 계약과 호환 변환의 정본

`POST /v1/calls`는 operation과 해당 input/output variant를 담은 `CallRequest` 하나로 모든 operation을 호출한다. HTTP reply 또는 `problem+json` fault가 결과를 표현한다. `@yoophi/workbench-client`의 `OperationMap`은 generated OpenAPI union에서 operation별 input/output을 추출하므로 호출자가 잘못된 짝을 만들면 TypeScript에서 막힌다.

화면 호환성의 정본 경계는 `COMMANDS`가 아니라 Rust compat 구현이다. [`workbench_compat.rs`](../../apps/agentic-workbench/src-tauri/src/inbound/workbench_compat.rs)는 legacy Tauri command의 실제 인자 타입을 `CallRequest`로 바꾸고, 기존 오류 문자열 및 decode 규칙을 유지한다. TypeScript의 [`COMMANDS`](../../apps/agentic-workbench/src/shared/api/transport/command-table.ts)는 같은 command 이름을 operation, bench 정책, input/output 변환, fault flavor로 번역한다.

이 표를 수정할 때는 단순히 TS 테스트를 고치는 것으로 충분하지 않다.

- `compat-parity.golden.json`은 command args, operation, 예상 input과 필요한 경우 화면 wire input을 고정한다.
- Rust parity/golden 검증은 Tauri가 실제로 deserialize하는 인자 타입과 compat input builder로 golden의 기대값을 다시 계산한다. DTO를 통째로 전달하는 경우에도 Rust compat 결과와 화면 wire가 서버 DTO로는 같음을 검증한다.
- TypeScript parity 검증은 golden의 모든 command가 `COMMANDS`에 정확히 하나 있고 같은 operation/input을 생산하는지 확인한다.
- `HttpTransport` 테스트는 bench 없음일 때의 legacy 반환값/오류, orchestration 결과의 창 binding, fault 문자열, `notApplied`/`unknown` 표시를 확인한다.

따라서 command의 의미를 바꾸려면 Rust compat, golden, `COMMANDS`, 그리고 결과·오류 테스트를 한 변경으로 다뤄야 한다. 서버 소유가 아닌 command를 네트워크 경로가 추측해서 전달해서는 안 된다.

## 창 부팅, 호출, 이벤트 구독

```mermaid
sequenceDiagram
    participant UI as WebView UI
    participant Tauri as Desktop commands
    participant Conn as Connection client
    participant Server as Loopback server
    participant Bench as Workbench runtime
    participant Event as Event client

    UI->>Tauri: get_workbench_mode
    Tauri-->>UI: external or embedded
    UI->>Tauri: get_workbench_connection
    Tauri-->>UI: baseUrl token expiresAt incarnation
    UI->>Conn: start
    Conn->>Server: POST handshake with bearer
    Server-->>Conn: selected version and serverEpoch
    UI->>Tauri: declare_network_delivery incarnation
    UI->>Tauri: ensure_window_bench open hint
    Tauri->>Bench: open or find bench for window principal
    Tauri-->>UI: benchId
    UI->>Server: POST calls with bearer and operation input
    Server->>Bench: Workbench.call principal request
    Bench-->>Server: reply or fault
    Server-->>UI: call outcome
    UI->>Server: POST event-tickets with bearer and cursors
    Server-->>UI: one-time ticket
    UI->>Server: WebSocket events with ticket
    Server->>Bench: Workbench.events principal cursors
    Server-->>Event: hello then event or gap frames
    Event-->>UI: legacy-shaped UI events
```

이 다이어그램은 네트워크 경로에서 handshake, 창 incarnation/bench 확보, HTTP call, ticket 기반 WebSocket 구독이 이어지는 순서를 보인다.

부팅은 한 번만 경로를 고른다. `get_workbench_mode` 실패도 **external**로 간주한다. `createConnection.start()`가 desktop이 발급한 connection 정보로 handshake하고, 반환된 현재 window `incarnation`을 `declare_network_delivery`에 등록해야 HTTP transport가 설치된다. 그 뒤에는 HTTP 호출과 event 구독이 같은 경로를 사용하며, 연결이 끊겨도 compat로 전환하지 않고 재연결한다.

**실패 의미는 모드별로 다르다.** 기본인 external 모드에서 connection 정보, handshake, incarnation, 또는 network delivery 선언 중 하나라도 실패하면 bootstrap 결과는 `failed`이고 연결 실패 상태로 남는다. compat fallback은 embedded 모드에서만 허용된다. 이때에만 `compatTransport`를 설치하고 이전 새로고침이 남긴 network-delivery 선언을 철회하여 앱 내부 삽입 전달을 되살린다. 외부 서버 실패를 embedded fallback으로 숨기면 독립 서버의 소유권·상태를 다른 runtime으로 바꾸므로 금지된다.

`ensure_window_bench`는 `ensure` command면 현재 창 principal에 묶인 bench를 열거나 찾고, `lookup`이면 이미 있는 bench만 반환한다. 따라서 `HttpTransport`는 command 정책에 따라 bench가 없을 때 서버 호출을 하지 않고 기존의 `null`, 빈 목록, 또는 기존 오류 문자열을 돌려준다. embedded에서 network delivery를 선언한 현재 `(label, incarnation)` 창에는 Tauri bridge가 이벤트 삽입을 하지 않아 WebSocket event와 중복되지 않는다. 외부 모드에는 원래 삽입 전달이 없다.

## Call 및 연결 실패 규칙

연결은 자격증명을 메모리에만 두고 TTL의 80% 시점에 갱신한다. 연결 손실 후에는 250 ms에서 10 s까지 jitter를 포함해 handshake를 재시도하며, 연속 실패가 임계값에 이르면 상태는 `disconnected`지만 재시도는 계속한다. 새 handshake의 `serverEpoch`가 이전 값과 다르면 bootstrap이 창을 재동기화한다.

`WorkbenchClient.call`의 네 결과는 UI/transport에서 구별해야 한다.

- `ok` 또는 `fault`: 서버가 응답했다.
- `notApplied`: 연결되지 않아 요청을 보내지 않았다.
- `unknown`: 요청을 보낸 뒤 응답을 받지 못했다. query는 재연결 후 새 request로 재시도할 수 있지만, mutation은 같은 idempotency key로 **같은 server epoch**에서만 한 번 더 보낸다. epoch가 바뀌면 idempotency 기록의 범위도 바뀔 수 있으므로 결과는 `unknown(epochChanged)`로 남긴다.

서버는 인증 뒤 body를 읽고, 수락한 call을 연결 handler와 분리된 task로 실행·추적한다. 따라서 클라이언트가 끊겨도 작업과 idempotency 결과 기록은 완료될 수 있고, shutdown은 새 call을 `503`으로 거절한 뒤 이미 수락한 call을 drain한다.

## 네트워크 보안 경계

이 adapter는 공개 원격 API가 아니라 desktop-local boundary이다.

- listener는 `127.0.0.1`의 임의 포트에만 bind한다. `Host`는 해당 포트의 정확한 `127.0.0.1` 또는 `localhost`여야 한다.
- 모든 request는 Host와 exact `Origin` 검사를 거친다. 허용 목록 밖, `null`, 빈 Origin은 거절한다. Origin이 없는 비브라우저 요청은 credential resolver가 별도로 판정한다.
- `/health/live`를 제외한 API route는 bearer 인증을 요구한다. desktop token은 256-bit 난수이며 저장 시에는 SHA-256 digest만 유지하고, WebView token은 정확한 Origin 및 창 principal에 묶여 15분 후 만료한다.
- browser가 WebSocket upgrade에 Authorization header를 안정적으로 싣지 못하므로, 먼저 bearer-authenticated `POST /v1/event-tickets`로 cursor와 Origin에 묶인 ticket을 받는다. ticket은 30초, 한 번만 유효하며 `take`는 원자적이다. Origin 불일치 시도도 ticket을 소비한다.
- router body limit은 기본 1 MiB이고 body read timeout은 30초다. WebSocket inbound message의 최대 크기는 64 KiB다. 이는 큰/느린 body나 읽지 않는 socket이 server 수명을 점유하지 못하게 하는 경계다.

WebSocket은 ticket의 principal과 cursor로 `Workbench.events`를 등록한 뒤에만 `hello`를 보낸다. client event layer는 stream별 socket을 열고, listener가 실제 반영을 마친 최소 sequence를 다음 ticket cursor로 사용한다. retention gap, listener 실패, epoch 변경에는 snapshot을 로드해 재동기화하며, `subscriberLagged`, shutdown, socket 손실에는 같은 cursor에서 backoff 재연결한다.

## 운영 및 확장 점검

1. **새 operation**: protocol registry/OpenAPI와 generated TypeScript types를 먼저 갱신하고, server exposure 및 principal/bench authorization을 검토한다. OpenAPI JSON을 수동 편집하지 않는다.
2. **새 legacy command**: Rust compat의 실제 변환을 먼저 정의하고 golden에 사례를 추가한 뒤 `COMMANDS`의 bench·input·output·fault 정책을 대응시킨다.
3. **새 이벤트 stream**: event schema, authorization, retention/gap 의미, client snapshot source와 cursor position을 함께 설계한다. 단순 `listen` 등록만으로 복구 의미가 생기지 않는다.
4. **bootstrap 변경**: external failure가 `failed`인지, embedded만 compat인지, incarnation이 현재 창 것인지, 선언 철회가 fallback에서 수행되는지를 테스트한다.
5. **운영 진단**: access log나 오류에 bearer/token/ticket 원문을 남기지 않는다. server epoch 변경은 화면 전체 재동기화 경계이며, mutation을 자동으로 다른 epoch에 재발송하는 신호가 아니다.

대표 검증 위치는 [`compat_parity_tests.rs`](../../apps/agentic-workbench/src-tauri/src/inbound/compat_parity_tests.rs), [`command-table.parity.test.ts`](../../apps/agentic-workbench/src/shared/api/transport/command-table.parity.test.ts), [`http-transport.test.ts`](../../apps/agentic-workbench/src/shared/api/transport/http-transport.test.ts), 그리고 `packages/workbench-client`의 connection/call/event recovery 테스트다. 서버의 Host/Origin, credential, ticket, route 및 drain 단위·계약 테스트는 [`crates/workbench-server/src`](../../crates/workbench-server/src/)에 있다.
