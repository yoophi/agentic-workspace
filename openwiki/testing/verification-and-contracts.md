---
type: verification guide
title: 검증·계약·CI 가이드
description: Turbo와 Cargo 품질 게이트, 생성 OpenAPI 계약의 drift 검사, Rust·TypeScript 호환성 parity 및 수명주기 통합 테스트를 변경 유형별로 선택하는 방법을 설명한다.
tags: [verification, contracts, ci, rust, typescript, testing]
verified:
  - by: openwiki/0.9.0
    at: 2026-12-01T15:21:58.637Z
sources:
  - id: openwiki-source-846e7f6440c6b75d9f0bb306
    resource: repo://.github/workflows/quality.yml
  - id: openwiki-source-f8189ebc44f72c9f3c31ead1
    resource: repo://apps/agentic-workbench/package.json
  - id: openwiki-source-b59370bde8f7babc87223461
    resource: repo://apps/agentic-workbench/src-tauri/src/inbound/compat_parity_tests.rs
  - id: openwiki-source-6f2e63d1a96a4e259ea78a5c
    resource: repo://apps/agentic-workbench/src/features/agent-run/ui/orchestration-workspace.stories.tsx
  - id: openwiki-source-4f93f855af7136634cecdf5f
    resource: repo://apps/agentic-workbench/src/shared/api/transport/command-table.parity.test.ts
  - id: openwiki-source-ecf09818475a44ced4a435cb
    resource: repo://apps/agentic-workbench/src/shared/api/transport/drain-exchange.itest.ts
  - id: openwiki-source-9d636be6fa42e7324b25a0ab
    resource: repo://apps/agentic-workbench/src/shared/api/transport/exchange-recovery.itest.ts
  - id: openwiki-source-f16d6e1a0f1d54d71fbe008c
    resource: repo://apps/agentic-workbench/src/shared/api/transport/no-direct-invoke.test.ts
  - id: openwiki-source-cb63af3d4e7a9daa76d6eccd
    resource: repo://apps/agentic-workbench/vitest.integration.config.ts
  - id: openwiki-source-382c18c08a6b7fbaea1f2612
    resource: repo://crates/workbench-core/tests/contract_suite.rs
  - id: openwiki-source-26c01177628d3535e6af524a
    resource: repo://crates/workbench-core/tests/crash_points_updates.rs
  - id: openwiki-source-c39828aa7d747110e780c317
    resource: repo://crates/workbench-core/tests/drain_entry.rs
  - id: openwiki-source-aa95afb94fd70727e1f29394
    resource: repo://crates/workbench-core/tests/http_health_openapi.rs
  - id: openwiki-source-b3ad79a513feae2f075666ab
    resource: repo://crates/workbench-core/tests/http_shutdown_edges.rs
  - id: openwiki-source-45f275d6cff2d580bea30ce2
    resource: repo://crates/workbench-core/tests/ledger_crash_points.rs
  - id: openwiki-source-d4670c731f465c8dcc5731a2
    resource: repo://crates/workbench-core/tests/server_stop.rs
  - id: openwiki-source-011daf264588bede78a63a40
    resource: repo://crates/workbench-protocol/src/bin/export_openapi.rs
  - id: openwiki-source-f158286eafd03c06ca9515f6
    resource: repo://crates/workbench-protocol/src/bin/export_operation_kinds.rs
  - id: openwiki-source-5b54a58d1b51cd490b0e7162
    resource: repo://package.json
  - id: openwiki-source-beb9a486ac8312eff9bd72a5
    resource: repo://packages/workbench-client/package.json
generated: { by: "openwiki/0.9.0", at: "2026-12-01T15:21:58.637Z" }
---

# 검증·계약·CI 가이드

이 저장소의 품질 게이트는 단순히 빌드가 되는지 확인하는 절차가 아니다. Rust protocol이 계약을 생성하고, TypeScript client와 화면 transport가 그 계약 및 기존 Tauri 호환 command를 소비하며, core 통합 테스트가 HTTP·재시작·drain 경계에서 관측 가능한 동작을 확인한다. 따라서 변경한 **경계**에 맞는 검증을 추가해야 한다.

관련 설계는 [Workbench server seam](../architecture/workbench-server-seam.md), [상태·신뢰성](../concepts/workbench-state-and-reliability.md), [서버 수명주기](../operations/server-lifecycle.md), [오케스트레이션과 agent 교환](../workflows/orchestration-and-agent-exchange.md), [Quickstart](../quickstart.md)를 함께 본다.

## CI가 보장하는 기준선

`.github/workflows/quality.yml`의 `validate` job은 pull request와 `main` push에서 **macOS 15** runner로 실행된다. Node **22**, `corepack enable`로 준비한 pnpm, stable Rust minimal toolchain을 사용하고, 의존성 설치는 반드시 다음과 같이 lockfile 변경을 허용하지 않는다.

```sh
pnpm install --frozen-lockfile
```

그 뒤 CI는 아래 순서로 계약 drift, TypeScript, 일반 frontend/shared 테스트와 build, 그리고 Rust 형식·lint·전체 테스트를 검사한다.

```sh
pnpm run generate:contracts
git diff --exit-code -- crates/workbench-protocol/openapi packages/workbench-client/src/generated
pnpm run check-types
pnpm run test
pnpm run build
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings -A clippy::double-must-use
cargo test --workspace --all-targets
```

`pnpm run test`는 Turbo의 `test` task를 workspace 의존성 방향으로 실행한다. 반면 `*.itest.ts`는 app의 기본 Vitest 설정이 아니라 별도 `vitest.integration.config.ts`에서만 포함된다. 즉, 실제 server host를 띄우는 화면 통합 테스트는 현재 CI의 위 `pnpm run test`에 자동으로 포함된다고 가정하면 안 되며, 해당 경계를 고쳤다면 로컬에서 명시적으로 실행해야 한다.

```sh
pnpm --filter @yoophi/agentic-workbench test:integration
```

로컬에서는 빠른 반복을 위해 대상 package 또는 단일 Rust integration test를 실행해도 된다. 그러나 그것은 CI와 동일한 환경도, 전체 품질 게이트도 아니다. 특히 로컬 `pnpm install`은 `--frozen-lockfile` 검사가 아니며, macOS/Node 22 조합도 강제하지 않는다. 병합 전에는 CI 명령 또는 이에 준하는 전체 검증을 기준으로 삼는다.

## 계약 생성과 drift 경계

`pnpm run generate:contracts`는 `@yoophi/workbench-client`의 `generate` script를 실행한다. 이 한 명령은 Rust `workbench-protocol`의 두 exporter를 사용해 다음 산출물을 다시 만든다.

1. `export_openapi`가 결정적 pretty JSON OpenAPI 문서를 `crates/workbench-protocol/openapi/workbench.openapi.json`에 쓴다.
2. `openapi-typescript`가 그 문서에서 `packages/workbench-client/src/generated/workbench.ts`를 만든다.
3. `export_operation_kinds`가 protocol의 operation kind를 TypeScript `packages/workbench-client/src/operation-kinds.ts`에 만든다.

CI의 `git diff --exit-code` 대상은 OpenAPI JSON과 `src/generated`이므로, protocol 변경 뒤에는 생성 결과를 커밋해야 한다. `operation-kinds.ts`도 generator가 쓰는 계약 산출물이므로 생성 diff를 검토하고 함께 커밋해야 한다. 생성 파일을 손으로 고쳐 통과시키지 말고 protocol 정의를 수정한 뒤 재생성한다.

```mermaid
flowchart TD
    Protocol["Rust workbench-protocol"] --> Openapi["export_openapi"]
    Openapi --> Spec["workbench.openapi.json"]
    Spec --> Types["openapi-typescript"]
    Protocol --> Kinds["export_operation_kinds"]
    Kinds --> KindFile["operation-kinds.ts"]
    Spec --> Diff["CI git diff"]
    Types --> Diff
```

*Rust protocol에서 생성 client 계약까지의 drift 검출 경로이다.*

실행 중에도 계약 문서는 검증된다. core HTTP 테스트는 인증된 `/openapi.json` 응답이 커밋된 OpenAPI 문서와 동일한지 확인하며, `/health/live`만 인증 없이 최소 응답을 제공하고 `/health/ready`와 `/openapi.json`은 인증을 요구한다. 이 검증은 생성 시점의 파일과 server가 실제로 제공하는 문서가 분리되지 않게 한다.

## 기존 command 호환성: Rust와 TypeScript의 이중 parity

화면의 기존 command 이름과 인자를 operation 호출로 옮기는 경계는 `src/shared/api/transport/command-table.ts`의 `COMMANDS`이다. 이 표는 operation, input 변환, bench 존재 규칙, 필요 시 결과/오류 변환을 가진다. 화면 코드가 server 소유 command를 Tauri `invoke`로 직접 호출하지 않도록 `no-direct-invoke.test.ts`가 app source를 검사한다. 명시된 데스크톱 표현·부팅 command만 직접 `invoke` 허용 목록에 남고, 그 목록과 `COMMANDS`는 서로 겹치면 안 된다.

parity는 같은 golden fixture를 양쪽에서 서로 다른 방식으로 검사한다.

- Rust `compat_parity_tests.rs`는 실제 Tauri compat 인자 타입과 input builder로 각 golden case를 재계산한다. 값이 달라지면 기본적으로 실패하며, 의도된 변경일 때만 `UPDATE_GOLDEN=1`로 golden을 다시 쓰고 diff를 검토한다. DTO 원본 wire JSON과 compat이 정규화한 JSON이 바이트 단위로 다를 수 있는 command도 서버 DTO로 decode한 결과가 같은지 확인한다.
- TypeScript `command-table.parity.test.ts`는 golden의 모든 command가 `COMMANDS`에 정확히 한 번 있고, 표가 `wire` 또는 expected input을 정확히 만든다고 확인한다.

따라서 command mapping을 바꿀 때 golden만 갱신하거나 TS 표만 수정해서는 충분하지 않다. Rust compat builder, golden, `COMMANDS`, 그리고 TypeScript parity를 함께 맞춘다. 이중 검증은 기존 desktop 호출 의미를 HTTP operation 입력으로 옮길 때의 누락·이름 오타·optional field 형태 차이를 잡는 보호막이다.

## 통합 테스트가 지키는 상태 경계

`crates/workbench-core/tests/contract_suite.rs`는 같은 fixture를 in-memory `runtime.call`과 실제 loopback HTTP 경로 모두에서 실행하고, 성공 reply 또는 fault의 관측 가능한 JSON을 비교한다. 저장소 길이, git worktree 수, 적용된 ledger record 같은 후속 상태도 fixture가 요구하면 확인한다. 이것이 adapter별로 같은 protocol 계약을 지켜야 하는 경계다.

ledger와 수명주기 변경은 단위 테스트만으로 끝내지 않는다.

- `ledger_crash_points.rs`와 `crash_points_updates.rs`는 pending 기록 직후, JSON 저장 직후, applied 전의 중단을 주입하고 재시작한다. 재조정 결과가 `applied` 또는 `unknown`인지, 같은 idempotency key가 부작용을 재실행하지 않고 저장 결과를 반환하거나 충돌로 보고되는지를 확인한다.
- `restart_retry.rs`는 재시작 뒤 사라진 epoch 범위 작업을 재전송해도 operation이 다시 실행되지 않으며, in-process와 HTTP가 같은 결과를 보이는지 확인한다. `bench.open`처럼 새 epoch에서 새 작업대를 여는 예외도 명시적으로 다룬다.
- `drain_entry.rs`는 모든 `OperationId`를 분류해 drain 중 새 작업은 `draining`/`notApplied`로 막고, query 및 종료 제어는 gate에서 막지 않음을 확인한다. stopping에서는 새 호출 전체가 `unavailable`이다.
- `server_stop.rs`는 default/wait/force stop, active work, lease 및 idle drain 전이를 확인한다. `http_shutdown_edges.rs`는 아직 받아들이지 않은 느린 HTTP 요청을 기다리지 않고 종료하고, 열린 WebSocket subscription을 정리하는 경계를 확인한다.

화면 쪽 `exchange-recovery.itest.ts`는 실제 test host에서 event journal gap 뒤 snapshot 재조정이 각 교환을 정확히 한 번 route·acknowledge하는지 검사한다. `drain-exchange.itest.ts`는 wait-stop 동안 acknowledge가 전송보다 먼저 일어나고, 권한 대기 turn이 끝난 뒤 continuation 표지가 있는 exchange delivery만 진행되어 server가 stop할 수 있음을 end-to-end로 확인한다.

## 변경 유형별 최소 검증 매트릭스

| 변경 유형 | 반드시 실행할 최소 검증 | 추가로 확인할 경계 |
| --- | --- | --- |
| protocol DTO, operation, OpenAPI 또는 operation kind | `pnpm run generate:contracts`; `git diff --exit-code -- crates/workbench-protocol/openapi packages/workbench-client/src/generated`; 관련 `cargo test` | HTTP/OpenAPI를 바꾸면 `cargo test -p workbench-core --test http_health_openapi`; adapter 동작을 바꾸면 `cargo test -p workbench-core --test contract_suite` |
| 기존 command→operation mapping, compat 입력, bench/error/result 변환 | Rust parity와 `command-table.parity.test.ts`를 포함한 app Vitest; `no-direct-invoke.test.ts` | golden 변경은 `UPDATE_GOLDEN=1`로 재생성 후 Rust·TS 양쪽 parity를 모두 통과시키고 diff를 리뷰 |
| ledger, idempotency, 재조정, restart | `cargo test -p workbench-core --test ledger_crash_points`; `cargo test -p workbench-core --test crash_points_updates`; `cargo test -p workbench-core --test restart_retry` | HTTP 결과도 바뀌면 `contract_suite`; unknown/applied가 stop 판단에 닿으면 `server_stop` |
| drain, stop, lease, HTTP shutdown 또는 WebSocket 종료 | `cargo test -p workbench-core --test drain_entry`; `cargo test -p workbench-core --test server_stop`; `cargo test -p workbench-core --test http_shutdown_edges` | 교환 전달/화면 재조정까지 바꾸면 `pnpm --filter @yoophi/agentic-workbench test:integration` |
| UI 상태·component·interaction | 영향받은 `*.test.ts` 또는 `*.test.tsx`를 포함한 `pnpm --filter @yoophi/agentic-workbench test` | 표현 상태가 여러 개인 component/page는 해당 Storybook story를 갱신하거나 추가하고 `pnpm --filter @yoophi/agentic-workbench build-storybook`으로 렌더 경계를 확인 |
| transport, network event, exchange 화면 흐름 | 관련 Vitest와 `pnpm --filter @yoophi/agentic-workbench test:integration` | server 상태 전이까지 바꾸면 위 drain/lifecycle Rust integration test도 함께 실행 |

Storybook은 서버 계약 검증의 대체물이 아니라 UI 표현 경계다. 예를 들어 `orchestration-workspace.stories.tsx`는 정상 orchestration workspace와 main runtime이 unavailable인 상태를 고정 fixture로 보여 준다. 새로운 빈 상태, 실패 상태, 권한/대기 상태처럼 사용자가 구별해야 하는 UI 분기를 추가했다면 그 상태를 대상으로 한 Vitest와 Storybook story를 함께 고려한다. 반대로 protocol·ledger 변경은 story만 통과해도 안전하지 않으며, 위의 생성·parity·Rust 통합 검증이 필요하다.

## 변경 전·후 실무 순서

1. 변경이 protocol 생성 경계, compat mapping, 영속/수명주기, UI 중 어디를 넘는지 식별한다.
2. protocol을 바꿨다면 먼저 `pnpm run generate:contracts`를 실행하고 생성 diff를 읽는다.
3. compat을 바꿨다면 Rust builder와 golden을 의도적으로 맞추고, `COMMANDS`와 두 parity 테스트를 실행한다.
4. crash/restart/drain 의미를 바꿨다면 정상 경로만 테스트하지 말고 중단 지점, 재시도 key, HTTP 경로, stop gate를 포함한 Rust integration test를 실행한다.
5. 화면 흐름을 바꿨다면 해당 Vitest, 실제 server가 필요한 `test:integration`, 그리고 표현 상태를 고정하는 Storybook 경계를 선택한다.
6. 마지막으로 전체 CI 기준선인 typecheck, test, build, formatting, Clippy, workspace test를 통과시킨다.

이 순서는 빠른 대상 검증으로 개발 시간을 줄이되, 생성 산출물·adapter parity·장애 후 상태처럼 서로 다른 계층에서만 드러나는 drift를 병합 전에 남기지 않기 위한 것이다.
