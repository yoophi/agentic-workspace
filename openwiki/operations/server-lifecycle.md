---
type: operations lifecycle
title: 서버 수명주기와 데스크톱 운영
description: 독립 agentic-workbench-server의 발견·기동·임대·유휴 종료·정지 절차와 Agentic Workbench 데스크톱의 external 및 embedded 운영 경계를 설명한다.
tags: [agentic-workbench, server-lifecycle, desktop, operations, release]
verified:
  - by: openwiki/0.9.0
    at: 2026-12-01T15:21:58.637Z
sources:
  - id: openwiki-source-5f85a94f6a66bd2056268152
    resource: repo://.github/workflows/release-agentic-workbench.yml
  - id: openwiki-source-26e224772a6e0abf53093e71
    resource: repo://apps/agentic-workbench-server/src/main.rs
  - id: openwiki-source-8a52dfea4b06336eeddb73c0
    resource: repo://apps/agentic-workbench/src-tauri/src/inbound/tauri_commands.rs
  - id: openwiki-source-1f995fc06b10a2021def5cd0
    resource: repo://apps/agentic-workbench/src-tauri/src/infrastructure/workbench_mode.rs
  - id: openwiki-source-e04d04bd89fce6a798e04b14
    resource: repo://apps/agentic-workbench/src-tauri/src/lib.rs
  - id: openwiki-source-2abfe543bcf2a0e3fc946d46
    resource: repo://crates/workbench-core/src/application/server_control.rs
  - id: openwiki-source-7c776e7a5bf5fce956997d54
    resource: repo://crates/workbench-desktop-client/src/lib.rs
  - id: openwiki-source-d6452cd3ff7d29570452f547
    resource: repo://crates/workbench-host/src/assembly.rs
  - id: openwiki-source-88e0d59cb6b4ce462cedca21
    resource: repo://crates/workbench-host/src/lifecycle/descriptor.rs
  - id: openwiki-source-7d22eacee05c7cfae8d8b574
    resource: repo://crates/workbench-host/src/lifecycle/ensure.rs
  - id: openwiki-source-41d1e26749b07af8a4f0fb78
    resource: repo://crates/workbench-host/src/lifecycle/lock.rs
  - id: openwiki-source-017ee0d5aee68b1e1c0ef26a
    resource: repo://crates/workbench-host/src/lifecycle/monitor.rs
  - id: openwiki-source-d720dc45f8503fc68384bc0d
    resource: repo://crates/workbench-host/src/lifecycle/server.rs
  - id: openwiki-source-165d2ea8977e003852a797d2
    resource: repo://crates/workbench-host/src/lifecycle/stop.rs
  - id: openwiki-source-7ee5c1ef6d35cbb7655fe87d
    resource: repo://scripts/build-aw-release.sh
generated: { by: "openwiki/0.9.0", at: "2026-12-01T15:21:58.637Z" }
---

# 서버 수명주기와 데스크톱 운영

`agentic-workbench-server`는 데이터 디렉터리마다 하나의 쓰기 주체를 제공하는 독립 프로세스다. 데스크톱은 기본적으로 이 프로세스에 연결하며, 창의 수명과 서버의 수명을 분리한다. 서버/데스크톱 HTTP 경계와 인증 모델은 [Workbench Server Seam](../architecture/workbench-server-seam.md), 상태와 복구 의미는 [Workbench State and Reliability](../concepts/workbench-state-and-reliability.md)를 함께 본다.

## 운영 모델과 진입점

서버 바이너리는 다음 명령을 제공한다. 모두 `--data-dir <dir>`를 요구한다.

| 명령 | 역할 | 주요 결과 |
| --- | --- | --- |
| `serve [--idle-timeout <sec>] [--log <file>]` | 단일 writer를 확보하고 런타임·MCP·루프백 HTTP를 조립하여 서빙한다. 기본 유휴 시간은 10분이다. | 정상 정지는 0, 이미 소유자가 있으면 3, 지원하지 않는 저장 스키마는 4 |
| `ensure` | 검증된 기존 서버에 붙거나, 없을 때만 새 `serve` 프로세스를 기동한다. 준비된 descriptor의 공개 JSON만 표준 출력으로 낸다. | 성공 0, 실패 1 |
| `status` | descriptor가 가리키는 인스턴스를 검증한 뒤 `server.status` JSON을 출력한다. | 서버 없음 2, 검증/호출 실패 1 |
| `stop [--wait | --force]` | 소유자 자격 증명으로 `server.stop`을 요청하고 해당 인스턴스 descriptor가 사라질 때까지 기다린다. | 성공 또는 서버 없음 0, `default`가 활동 작업에 막히면 5 |

`serve`는 알 수 없는 더 새 저장 스키마를 읽기 전 읽기 전용 검사로 거절한다. 따라서 오래된 실행 파일로 새 데이터 디렉터리를 열어 쓰는 것을 피한다. `ensure`가 새 프로세스를 만들 때는 호출자의 프로세스 그룹에서 분리하고 표준 입출력을 끊으며 오류를 `workbench/server/server.log`에 기록한다. 개발 셸이나 호출 데스크톱이 종료되어도 공유 서버가 즉시 함께 죽지 않는 이유다.

## 소유권과 descriptor

데이터 디렉터리 아래 `workbench/server/`는 0700이며, 다음 파일이 서버 발견과 상호 배제를 구성한다.

- `owner.lock`은 서버가 실행 전체 동안 보유하는 0600 잠금이다. 이것이 단일 writer의 정확성 조건이며, 다른 프로세스는 잠금을 얻지 못하면 저장소를 열지 않는다. 프로세스가 죽으면 OS가 잠금을 해제한다.
- `startup.lock`은 `ensure` 호출을 짧게 직렬화하는 최적화다. 정확성은 여전히 `owner.lock`에 있다.
- `server.json`은 준비 완료된 endpoint만 광고한다. `instanceId`, `serverEpoch`, `baseUrl`, 버전/프로토콜/스키마 정보와 owner token을 포함한다. 파일은 0600 임시 파일 작성, fsync, rename, 디렉터리 fsync 순서로 원자적으로 publish된다. PID는 진단용이지 생존성이나 동일성 판정용이 아니다.

`ensure`는 먼저 `startup.lock` 아래에서 기존 descriptor의 인스턴스 신원, 자격 증명 및 `server.status`가 서빙 상태인지를 제한 시간 내 검증한다. 실패했을 때 `owner.lock`을 얻을 수 있으면 stale descriptor를 지우고 새 서버를 기동한다. 잠금이 계속 잡혀 있으면 준비 중 또는 drain 중인 기존 소유자가 있다고 보고 반복 검증/재시도한다. 준비된 새 descriptor만 반환하므로, descriptor가 있다고 해서 무조건 연결 가능한 것은 아니다.

```mermaid
stateDiagram-v2
    [*] --> Ensure
    Ensure --> Verified: descriptor verifies and serving
    Ensure --> StartCandidate: descriptor invalid or absent
    StartCandidate --> WaitOwner: owner lock held
    WaitOwner --> Ensure: retry verification and lock
    StartCandidate --> Spawn: owner lock free
    Spawn --> Assemble: lock then schema then host
    Assemble --> Published: endpoint ready and descriptor published
    Published --> Serving
    Serving --> IdleDrain: no leases and no active work past timeout
    Serving --> WaitDrain: stop wait
    Serving --> Stopping: stop default with no active work
    WaitDrain --> Stopping: active work reaches zero
    IdleDrain --> Serving: lease acquired
    IdleDrain --> Stopping: leases and active work remain zero
    Serving --> Stopping: stop force or SIGTERM or SIGINT
    Stopping --> Drain: close admission and benches
    Drain --> Cleanup: HTTP and MCP calls drained
    Cleanup --> [*]: remove own descriptor then release lock
```

*서버 발견부터 descriptor publish, 임대·유휴 판단, 정지와 drain, 그리고 잠금 해제까지의 실제 수명주기다.*

## 임대, 활동 작업, 유휴 종료

external 데스크톱 클라이언트는 최초 연결 시 `ensure` 후 `lease.acquire`를 호출하고, lease ID가 있으면 10초마다 갱신한다. 일시적인 갱신 오류는 연결을 즉시 잊지 않고 다음 주기에 재시도한다. 서버가 lease를 모르면 새 lease를 획득한다. 앱 종료에서는 창 폐기를 먼저 짧은 상한 안에 흘려보낸 후 lease를 해제한다.

서버 monitor는 100 ms 주기로 `ServerControl::tick`을 호출한다. lease가 0이고 관문 예약 및 활동 작업이 0인 상태가 `--idle-timeout` 동안 계속되면 idle drain으로 전환한다. 이때 새 lease가 들어오면 다시 serving으로 복귀한다. 활동 작업에는 수락된/예약된 호출, 실행 중 run, 관련 orchestration task·알림·교환 및 pending ledger 작업 등이 포함되며, 읽지 못한 활동 원천은 안전하게 정지를 막는다. 반대로 단순 `unknown` ledger 항목은 보고 대상이지 활동 작업으로 세지 않는다.

## 종료 의미와 순서

`stop`의 세 mode는 서로 다르다.

- **`default`**: 활동 작업이 하나라도 있으면 거절하고 blocker JSON을 출력한다. 활동 작업이 없을 때만 곧바로 `stopping`으로 전이한다.
- **`--wait`**: 새 작업의 admission을 닫고 drain한다. 기존 활동 작업이 끝나면 monitor가 `stopping`으로 전이한다. CLI는 이 경우 완료 deadline을 두지 않는다.
- **`--force`**: admission을 닫고 모든 bench를 닫아 run을 취소하고 권한 대기를 해제한 뒤 `stopping`으로 전이한다. `SIGTERM`과 `SIGINT`도 force와 같은 의미이며 30초 `SIGNAL_STOP_CAP`을 넘기면 남은 호출을 포기한다.

`stopping` 이후 host 종료는 수락된 HTTP 호출을 닫고, 모든 bench를 닫고, HTTP 호출과 분리된 MCP 호출을 drain한다. descriptor는 **자기 `instanceId`의 것일 때만** 제거한다. 런타임을 내린 뒤 descriptor를 제거하고, 정상 teardown일 때 마지막으로 `owner.lock`을 놓는다. runtime teardown 상한을 넘겨 남은 blocking 작업이 있을 때는 잠금을 보유한 채 프로세스를 끝내 OS가 잠금을 해제하게 하므로, 다음 writer가 아직 쓰는 저장소를 여는 경쟁을 막는다.

## Agentic Workbench 모드

`AW_WORKBENCH_MODE`가 없거나 `external`이면 기본 external 모드다. Tauri 앱은 앱 안에 runtime을 만들지 않고 첫 연결 요청에서 bundled/개발 서버 실행 파일을 발견해 공유 서버에 붙는다. 실행 파일 탐색 우선순위는 `AW_WORKBENCH_SERVER_PATH`, 앱 실행 파일 옆의 `agentic-workbench-server`, 개발 target 산출물이다. 외부 모드에는 legacy Tauri compatibility command를 처리할 앱 내부 runtime이 없으므로 정해진 “Workbench server is external” 오류로 거절한다.

중요하게 **창을 닫거나 앱을 Quit하는 일은 서버 shutdown을 뜻하지 않는다.** external 종료 경로는 살아 있는 창 토큰을 `closeBench: false`로 retire하고 lease를 놓을 뿐 `close_all_benches`를 호출하지 않는다. 다른 창/클라이언트가 같은 데이터 디렉터리의 서버와 lease를 공유할 수 있고, 마지막 lease와 활동 작업이 사라진 뒤에야 idle policy가 서버를 멈출 수 있다.

`AW_WORKBENCH_MODE=embedded`는 개발·시험용 호환 경로다. 앱이 `owner.lock`을 확보하고 동일한 host assembly를 앱 안에서 시작하며 `mode: embedded` descriptor를 publish한다. external 서버와 embedded 서버는 같은 lock을 공유하므로 같은 데이터 디렉터리를 동시에 쓸 수 없다. embedded에서만 앱 내부 runtime과 compatibility command가 존재한다. HTTP endpoint 기동 실패 시에도 이 **embedded compatibility 경로의 runtime/MCP는 남아 앱이 계속 동작할 수 있지만**, external 모드가 이를 fallback으로 사용하거나 앱에 runtime을 생성하는 것은 아니다. 앱 종료 시 embedded는 descriptor를 withdraw하고 HTTP/MCP 호출을 drain하며 bench를 닫는다.

## macOS 배포 운영

릴리스 workflow는 `vYYYY.M.PATCH` 또는 `vYYYY.M.PATCH-rc.N` 태그만 허용한다. build script는 macOS에서만 실행되고, clean working tree 및 HEAD를 가리키는 annotated 태그를 요구한다. CALVER는 Tauri bundle과 About metadata에 build-time으로 주입되며, 같은 버전의 `agentic-workbench-server`를 Apple Silicon sidecar로 빌드해 앱에 포함한다.

빌드 검증은 sidecar와 앱의 arm64 여부, codesign, 번들 서버의 `ensure`가 광고하는 CALVER, DMG 무결성 및 mount된 앱을 확인한다. `release-artifacts/<version>/`에는 DMG와 SHA-256 checksum 파일을 만든다. workflow는 그 두 파일을 GitHub release에 게시한다. 안정 버전은 workflow가 Developer ID certificate와 Apple ID/notarization 관련 secrets를 모두 요구하며, build script가 stapler validation과 Gatekeeper 검사를 수행한다. RC는 stable secret 요구 대상이 아니며, 코드상 이 조건부 검증을 넘어선 서명·공증 보장을 문서화하지 않는다.

## 변경 및 확인 지점

수명주기 변경은 lock/descriptor, `ensure`, server control, desktop client를 함께 검토해야 한다. 특히 새 종료 조건은 활동 작업 집계와 gate 세대 검증을 함께 바꾸어야 하며, descriptor 삭제가 lock 해제보다 앞서거나 다른 인스턴스의 descriptor를 지우지 않게 해야 한다.

집중된 회귀 확인에는 `workbench-host` lifecycle의 descriptor/lock/ensure/server 테스트, `workbench-core`의 `ServerControl` drain·idle 판정 테스트, 그리고 `workbench-desktop-client`의 lease renew/reacquire·window retirement·exit tests가 포함된다. 전체 확인 방법은 [Verification and Contracts](../testing/verification-and-contracts.md), 설치와 개발 진입점은 [Quickstart](../quickstart.md)를 따른다.
