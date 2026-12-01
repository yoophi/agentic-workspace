# AW 서버 API와 두 클라이언트

`agentic-workbench-server`가 작업대(bench), 에이전트 실행(run), 실행 이벤트를 관리한다. AW와 `aw-tui`는 같은 로컬 서버의 HTTP API를 사용한다. 두 화면에서 동일한 대화를 보려면 같은 서버의 같은 작업대와 실행을 선택해야 한다.

일반 브라우저에서 같은 서버의 ACP 에이전트와 대화하는 기능은 [AW 서버가 제공하는 ACP 웹 채팅 설계](aw-server-web-chat-design.md)에 제안했다.

## AW와 aw-tui의 차이

| 구분 | AW 데스크톱 | aw-tui |
| --- | --- | --- |
| 서버 연결 | 기본 `external` 모드에서 Tauri 셸이 서버를 찾고 필요하면 기동한다. 데스크톱 사용권(lease)을 얻고 WebView에 창 전용 토큰을 전달한다. | 실행 중인 서버의 `server.json`을 읽고 Rust 클라이언트가 로컬 소유자 자격으로 접속한다. `--descriptor`, `AW_SERVER_DESCRIPTOR`, 기본 경로 순으로 안내 파일을 선택한다. |
| 작업 범위 | 일반 실행은 해당 worktree 창의 작업대에 속한다. 창·패널·타일 배치는 데스크톱이 표시한다. | 터미널에서 프로젝트와 작업대를 선택한다. `aw --acp <agent> [directory]` 경로는 작업 디렉터리와 소유자가 일치하는 작업대를 재사용하거나 새로 연다. |
| 실행 시작 | `run.start`에 최초 요청을 담아 에이전트 실행과 첫 프롬프트를 시작한다. | `run.createSession`으로 새 세션 또는 저장된 세션을 입력 대기 상태로 열고, 첫 메시지를 `run.sendPrompt`로 보낸다. |
| 이벤트 수신 | 자체 실행은 일회용 티켓으로 WebSocket을 구독한다. 재동기화에 `run.replay`를 사용한다. | `run.replay`에 마지막으로 반영한 순번을 넣고 반복 조회한다. |
| 같은 대화 이어가기 | 같은 worktree의 실행 중이지 않은 패널에서 **CLI 세션 열기**를 선택한다. Tauri 셸이 경로와 CLI 작업대의 소유자를 확인한 뒤 해당 `benchId`·`runId`로 조회, 입력, 권한 응답을 보낸다. | 실행 목록에서 기존 대화를 열어 보관 중인 이벤트를 읽고, 활성 실행에는 후속 메시지와 권한 응답을 보낼 수 있다. |

macOS 기본 배포에서 서버는 앱 번들 안의 독립 실행 파일이다. 데스크톱 앱 종료 시 앱의 lease를 반납하며, 서버는 lease와 진행 중인 작업이 모두 없는 상태가 기본 10분간 이어지면 종료한다. TUI는 종료 과정에서 추적 중인 활성 실행에 취소 요청을 보낸다. 개발용 `AW_WORKBENCH_MODE=embedded`는 AW 프로세스 안에서 서버를 구동한다. [데스크톱 연결](../crates/workbench-desktop-client/src/lib.rs) · [TUI 종료 처리](../apps/aw-tui/src/lib.rs) · [서버 수명주기](../crates/workbench-host/src/lifecycle/monitor.rs)

## Swagger UI 열기

서버는 `127.0.0.1`의 동적 포트를 사용한다. 아래 예시는 macOS 기본 AW 데이터 디렉터리와 저장소에서 빌드한 서버를 사용한다. 별도 데이터 디렉터리로 시작했다면 같은 경로를 지정한다. 명령에는 `jq`가 필요하다.

```sh
cargo build --locked -p agentic-workbench-server
aw_data_dir="$HOME/Library/Application Support/com.yoophi.agentic-workbench"
aw_server=./target/debug/agentic-workbench-server
"$aw_server" ensure --data-dir "$aw_data_dir" >/dev/null
aw_url=$("$aw_server" status --data-dir "$aw_data_dir" | jq -er .baseUrl)
aw_descriptor="$aw_data_dir/workbench/server/server.json"
open "$aw_url/swagger-ui/"
```

이미 사용 중인 서버가 이전 버전이면 `ensure`는 그 서버에 연결한다. 개발 빌드를 별도로 시험하려면 위 예시에서 `aw_data_dir=$(mktemp -d)`로 새 데이터 디렉터리를 지정한다.

브라우저에서 **JSON 파일 열기**를 선택하고 저장소의 `crates/workbench-protocol/openapi/workbench.openapi.json`을 열면 토큰 없이 계약을 탐색할 수 있다. **서버 명세 열기**는 입력한 Bearer 토큰으로 같은 서버의 `GET /openapi.json`을 조회한다. 현재 서버 빌드에 해당하는 명세가 필요할 때 사용한다. UI는 열람용이며, 실제 호출은 아래의 HTTP 클라이언트 예제로 실행한다. Swagger UI의 JS와 CSS는 서버 바이너리에 포함된다. [생성된 OpenAPI JSON](../crates/workbench-protocol/openapi/workbench.openapi.json)

## HTTP와 WebSocket 경로

| 경로 | 인증 | 용도 |
| --- | --- | --- |
| `GET /health/live` | 공개 | 프로세스 응답 여부 |
| `GET /health/ready` | Bearer | 요청 처리 가능 여부, 상태, 서버 세대 |
| `GET /openapi.json` | Bearer | 현재 서버의 OpenAPI 3.1 계약 |
| `POST /v1/system/identify` | 공개 | nonce로 서버 인스턴스 증명. 네이티브 클라이언트는 소유자 토큰을 보내기 전에 증명을 확인한다. |
| `POST /v1/system/handshake` | Bearer | 지원 프로토콜 버전 협상, `serverEpoch`와 `contractHash` 조회 |
| `POST /v1/calls` | Bearer | `project.list`, `run.start`, `run.replay` 등 단일 operation 호출 |
| `POST /v1/event-tickets` | Bearer | 지정한 스트림의 WebSocket 구독용 일회용 티켓 발급 |
| `GET /v1/events?ticket=…` | 일회용 티켓 | WebSocket 업그레이드. 티켓 발급과 같은 Origin을 사용한다. |

## HTTP 호출 예시

위에서 확인한 서버 주소에 작업공간 프로젝트 목록을 요청한다. 네이티브 클라이언트용 소유자 토큰은 Origin 헤더가 없는 요청에 사용한다. 아래 함수는 지정한 데이터 디렉터리의 안내 파일에서 토큰을 읽고, curl에 표준 입력으로 인증 헤더를 전달한다. [소유자 인증](../crates/workbench-host/src/lifecycle/identity.rs)

```sh
aw_auth_header() {
  jq -er '"Authorization: Bearer " + .ownerToken' "$aw_descriptor"
}

aw_auth_header | curl --fail-with-body -sS -H @- \
  --json '{"protocolVersion":1,"requestId":"list-projects","operation":"project.list","input":{}}' \
  "$aw_url/v1/calls"

aw_auth_header | curl --fail-with-body -sS -H @- \
  "$aw_url/openapi.json" -o openapi.json
```

변경 명령의 멱등성 요구사항은 operation별 `CallRequest` 스키마에서 확인한다. 같은 변경 요청을 재시도할 때는 처음 쓴 `idempotencyKey`를 다시 사용한다. [호출 계약](../crates/workbench-protocol/src/call.rs) · [operation 명세](../crates/workbench-protocol/openapi/workbench.openapi.json)

## WebSocket 구독 예시

먼저 `POST /v1/system/handshake`에 `{"supportedProtocolVersions":[1]}`을 보내 `serverEpoch`를 얻는다. 관찰할 실행 ID와 그 세대를 아래 티켓 요청에 넣는다. `afterSequence`는 클라이언트가 마지막으로 반영한 순번이고, 처음 읽을 때는 0이다.

```json
{
  "cursors": [
    {"streamId": "run:<runId>", "epoch": "<serverEpoch>", "afterSequence": 0}
  ]
}
```

이 본문을 Bearer 인증과 함께 `POST /v1/event-tickets`로 보내면 `ticket`과 `expiresAt`이 반환된다. 30초 이내에 같은 서버의 `ws://127.0.0.1:<port>/v1/events?ticket=<ticket>`으로 연결한다. 서버는 첫 프레임으로 `hello`를 보내고 이어서 `event`, `gap` 또는 `fault`를 보낸다. 재연결할 때는 마지막으로 반영한 순번으로 새 티켓을 발급받는다. 보관 범위를 벗어나 `gap`을 받으면 해당 스트림의 스냅샷을 다시 조회한다. [티켓 발급과 WebSocket 처리](../crates/workbench-server/src/routes/events.rs) · [AW 재동기화](../apps/agentic-workbench/src/shared/api/transport/network-events.ts)

## 명세 갱신

저장소 루트에서 아래 명령을 실행하면 Rust의 operation 레지스트리와 HTTP 경로 정의로 OpenAPI JSON, TypeScript 타입을 다시 생성한다. 계약 테스트는 생성 결과와 커밋된 JSON의 일치를 확인한다. [명세 생성기](../crates/workbench-protocol/src/openapi.rs) · [HTTP 경로 정의](../crates/workbench-protocol/src/transport-paths.json)

```sh
pnpm run generate:contracts
cargo test --locked -p workbench-protocol committed_openapi_matches_registry
```
