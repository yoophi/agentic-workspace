# AW 서버가 제공하는 ACP 웹 채팅 설계

**제안 상태.** 로컬에서 실행 중인 `agentic-workbench-server`가 자기 HTTP 포트의 `/chat/`에서 HTML·CSS·JavaScript를 제공한다. 사용자는 브라우저에서 에이전트를 선택하고, 응답을 실시간으로 읽고, 도구 사용을 승인하거나 거절하고, 대화를 종료할 수 있다. 브라우저는 AW의 HTTP·WebSocket 클라이언트이고, ACP 에이전트의 실행·표준 입출력·권한 중개는 AW 서버가 담당한다. 이 문서의 `chat` 명령과 웹 인증 경로는 구현 제안이다.

## 사용자가 대화를 여는 방법

1. 터미널에서 아래 **제안 명령**을 실행한다. 런처는 필요하면 서버를 기동하고 안내 파일로 인스턴스 신원을 검증한다. 현재 디렉터리를 작업 경로로 확정하고, 기본 브라우저에 `http://127.0.0.1:<port>/chat/`를 연다. 터미널에는 일회용 연결 코드와 다시 열 때 쓸 대화 ID가 표시된다.
2. 브라우저에 코드를 입력하면 작업 경로와 사용할 수 있는 에이전트가 표시된다. 에이전트를 선택하고 **대화 시작**을 누르면 입력 대기 상태의 ACP 세션을 만든다. 서버의 `sessionCreated`를 받은 뒤 첫 메시지를 보낼 수 있다.
3. 대화 화면은 사용자가 보낸 메시지, 스트리밍 응답, 도구 상태를 순서대로 표시한다. 권한 요청에는 에이전트가 제시한 선택지를 보여 준다. **대화 종료**는 실행을 취소한다. 탭을 닫으면 연결만 끊기고, 같은 서버의 유예 시간 안에 다시 열어 대화를 이어갈 수 있다.

예를 들어 macOS 기본 데이터 디렉터리에서 새 대화를 여는 명령은 다음과 같다.

```sh
aw_data_dir="$HOME/Library/Application Support/com.yoophi.agentic-workbench"
agentic-workbench-server chat --data-dir "$aw_data_dir" --workspace .
```

대화를 다시 열 때는 마지막 인자 `--workspace .`를 `--resume 대화ID`로 바꾸고 터미널에 표시됐던 ID를 넣는다.

첫 버전은 해당 Mac의 루프백에 있는 서버, 사용자가 선택한 작업 경로 한 곳, 브라우저 대화당 실행 하나를 대상으로 한다. 같은 디렉터리에서 AW나 TUI로 먼저 시작한 실행에는 별도 소유권이 있으므로, 대화 경로만 일치한다는 이유로 웹 권한을 부여하지 않는다. [서버의 소유자·작업대 모델](adr/0009-standalone-server-and-owner-principal.md)

## 요청 흐름

```mermaid
sequenceDiagram
    actor U as 사용자
    participant L as 로컬 런처
    participant B as 브라우저
    participant S as AW 서버
    participant A as ACP 에이전트
    U->>L: 작업 경로로 chat 실행
    L->>S: 신원 확인 후 소유자 자격으로 연결 코드 요청
    L-->>U: 일회용 코드와 대화 ID 표시
    B->>S: GET /chat/
    S-->>B: 정적 화면
    U->>B: 연결 코드 입력
    B->>S: 일회용 코드 교환
    S-->>B: 대화 전용 연결 정보와 작업대
    B->>S: 대화 토큰으로 handshake
    S-->>B: 프로토콜 버전과 서버 epoch
    B->>S: run.createSession
    S->>A: initialize 및 session/new
    B->>S: 이벤트 티켓 발급 후 run 스트림 구독
    S-->>B: sessionCreated 포함 보관 이벤트와 실시간 이벤트
    U->>B: 메시지 전송
    B->>S: run.sendPrompt
    S->>A: session/prompt
    A-->>S: 응답 조각 또는 권한 요청
    S-->>B: WebSocket 이벤트
    opt 권한 요청
        U->>B: 허용 또는 거절 선택
        B->>S: run.respondPermission
        S->>A: 권한 응답 전달
    end
    S-->>B: promptCompleted
```

서버가 `run.createSession`에 응답할 때는 실행 ID만 확보된 상태다. 세션 준비 이벤트가 소켓보다 먼저 도착해도 클라이언트가 `run.replay`와 실시간 구독을 맞춰 복구한다. `promptCompleted`는 다음 메시지를 받을 시점이며, 실행 종료는 `completed`·`cancelled` 또는 종료를 표시한 replay 응답으로 판정한다. [입력 대기 ACP 계약](idle-acp-session-http.md) · [공유 클라이언트의 구독·복구](../packages/workbench-agent-client/src/client.ts)

## 정적 파일과 인증

| 경로 | 접근 주체와 동작 |
| --- | --- |
| `GET /chat/`, `GET /chat/assets/<파일>` **신규** | 공개 화면과 빌드에 포함된 파일만 제공한다. HTML에는 작업 경로, 대화 기록, 자격 증명이 없다. 파일 이름을 빌드 매니페스트에서 찾고 등록되지 않은 경로는 404를 반환한다. |
| `POST /v1/web-chat/launch` **신규** | 신원을 확인한 네이티브 소유자가 새 대화의 작업 경로 또는 재개할 `chatId`를 보낸다. 서버는 `chatId`, 일회용 코드, 만료 시각을 반환한다. `chatId`만으로는 접속할 수 없다. |
| `POST /v1/web-chat/exchange` **신규** | 정규 브라우저 Origin에서 코드를 원자적으로 한 번 소비한다. 서버는 대화 주체가 소유한 전용 작업대를 확보하고 `token`, `expiresAt`, `chatId`, `benchId`, 지정한 `runId`, 실행 생성 상태와 허용된 에이전트 선택지를 반환한다. 재발급은 기존 작업대·실행을 가리킨다. |
| `POST /v1/web-chat/renew` **신규** | 만료 전의 대화 토큰을 같은 주체·Origin의 짧은 토큰으로 교체한다. `connectionProvider`가 이를 호출해 기존 TypeScript 연결 클라이언트에 공급한다. |
| `POST /v1/system/handshake`, `POST /v1/calls` **기존** | 대화 전용 Bearer로 프로토콜을 협상하고 세션 생성·전송·권한 응답·취소·기록 조회를 한다. |
| `POST /v1/event-tickets`, `GET /v1/events?ticket=…` **기존** | 이 대화의 `run:<runId>`에만 일회용 티켓을 발급한다. 브라우저는 같은 Origin에서 WebSocket을 연다. |

현재 host는 `127.0.0.1`의 동적 포트에 바인딩하며 Origin 허용 목록에는 데스크톱 WebView 출처만 들어 있다. 따라서 HTML을 라우터에 추가하는 것만으로는 브라우저의 POST나 WebSocket이 동작하지 않는다. 바인딩 직후 실제 주소로 정규 Origin을 만들고 웹 채팅과 관련 API에 정확히 일치할 때만 허용한다. 기존 Host 검사, 데스크톱 창 토큰 발급 및 MCP의 Origin 정책은 각각 유지한다. 소유자 토큰은 네이티브 런처가 사용하며 브라우저로 전달하지 않는다. [HTTP 서버 조립](../crates/workbench-host/src/http.rs) · [Host·Origin 정책](../crates/workbench-server/src/origin.rs) · [소유자 토큰 검사](../crates/workbench-host/src/lifecycle/identity.rs)

**권한과 수명.** 서버는 대화별 주체·작업 경로·작업대·예약한 실행 ID·서버 epoch를 함께 관리한다. HTTP 호출과 이벤트 구독 양쪽에서 대화의 주체와 대상이 일치해야 한다. `run:write` scope만으로는 허용 범위가 넓으므로 웹 주체에는 아래 다섯 operation만 허용한다. 최초 생성 시에도 토큰의 실행 ID와 현재 생성 상태를 확인한다. [기존 operation·scope 목록](../crates/workbench-protocol/src/operations/mod.rs) · [run 구독 권한 검사](../crates/workbench-core/src/application/workbench_runtime.rs)

| 허용 operation | 서버가 확인할 내용 |
| --- | --- |
| `run.createSession` | 해당 작업대와 예약한 실행 ID, 허용 목록에 있는 에이전트·모델만 받는다. 작업 경로와 권한 모드는 서버가 확정한다. 브라우저가 보낸 임의의 실행 명령, 환경 변수, MCP 서버, 자동 승인, 외부 세션 재개 설정은 거절한다. 같은 생성 요청을 재시도해도 실행은 하나다. |
| `run.sendPrompt` | 자기 실행의 준비 상태를 확인하고 사용자 전송 한 건에 멱등 키 하나를 사용한다. |
| `run.respondPermission` | 같은 실행에서 아직 응답을 기다리는 `permissionId`와 제시된 `optionId`인지 확인한다. |
| `run.replay` | 자기 작업대·실행의 보관 범위와 기록만 반환한다. |
| `run.cancel` | 자기 실행을 종료하고 대기 중인 권한 요청을 정리한다. |

초깃값으로 연결 코드는 2분, 대화 토큰은 15분 유효하게 한다. 코드는 무작위로 생성하고 서버에는 해시만 보관하며 시도 횟수와 동시 발급 수를 제한한다. 원문은 터미널과 교환 요청 본문에서만 쓰고, 페이지 URL·로그에 남기지 않는다. 토큰은 페이지 메모리에 둔다. 페이지를 새로고침한 경우 런처의 `--resume`으로 새 코드를 받아 같은 대화에 붙는다. 재개 성공 시 이전 탭의 자격·미사용 티켓을 폐기하고 열린 구독도 닫는다. 토큰 만료는 열린 소켓에도 적용하며, 정상 갱신한 탭은 새 티켓과 마지막 반영 순번으로 이어받을 수 있다.

교환에 실패한 코드가 틀렸는지, 이미 쓰였는지, 만료됐는지는 동일한 401로 응답한다. 권한 밖의 입력·대상은 403, 교환 시도 제한은 429로 응답한다. 코드 소비 뒤 응답을 잃었을 때는 `--resume`이 새 코드를 발급한다. 작업대는 `chatId`별로 한 번만 만들고, 최초 실행은 예약한 `runId`와 고정된 생성 멱등 키로 결과를 회수한다. 동시에 재개하거나 생성 응답을 잃어도 두 번째 ACP 프로세스가 생기지 않아야 한다.

탭 종료 신호는 유실될 수 있으므로 서버가 만료와 정리를 맡는다. 유효한 웹 접속 동안에는 서버가 대화별 임대를 유지한다. 마지막 토큰 만료 뒤 10분간 재개가 없으면 해당 대화의 실행·작업대·임대를 정리한다. **대화 종료**는 즉시 실행을 취소한다. 서버 재시작 시 이전 코드·토큰·커서는 만료되며 화면은 새 연결을 안내한다. [서버 유휴 종료](../crates/workbench-host/src/lifecycle/monitor.rs) · [이벤트 티켓 저장소](../crates/workbench-server/src/tickets.rs)

## 구현 경계

| 위치 | 변경 내용 |
| --- | --- |
| `apps/aw-web-chat/src` **신규** | Vite 기반 정적 프런트엔드. `app`에서 연결을 조립하고 `pages`에 연결·대화 화면을 둔다. 에이전트 선택, 메시지 전송, 권한 응답은 `features`, 대화 모델 연결은 `entities`가 맡는다. 작업 경로, 연결·준비 상태, 메시지 전송 결과, 기록 누락을 화면에 표시한다. |
| `packages/workbench-agent-client` **확장** | `createAgentChatClient`의 전송·권한 응답·종료·구독을 재사용한다. 현재 `connect()`는 직접 `bench.open`을 호출하고 공개 인터페이스에는 기존 실행에 붙는 방법이 없다. 서버가 반환한 작업대와 실행을 받아 연결하는 경로를 추가한다. 기존 소비자의 작업대 생성 동작은 보존한다. [클라이언트 인터페이스](../packages/workbench-agent-client/src/types.ts) |
| `crates/workbench-server` · `crates/workbench-host` · `crates/workbench-core` | HTTP 어댑터는 정적 파일과 인증 경로를 제공하고, host는 코드·토큰·임대 수명을 조립한다. core는 대화 주체의 작업대 소유, 실행 생성 및 허용 operation·입력 검사를 담당한다. 수송 계층은 protocol 포트로 호출한다. [현행 정적 파일 처리](../crates/workbench-server/src/routes/swagger_ui.rs) · [HTTP 호출 처리](../crates/workbench-server/src/routes/calls.rs) |
| `apps/agentic-workbench-server` · 배포 빌드 | 기존 `ensure`·신원 검증을 재사용해 `chat` 런처를 추가한다. 프런트 빌드는 HTML과 해시가 붙은 자산 매니페스트를 생성한다. 생성물을 서버 crate에 포함해 깨끗한 체크아웃의 Cargo 빌드와 배포 바이너리 모두 Node·CDN 없이 화면을 제공한다. CI에서는 프런트를 다시 빌드해 매니페스트와 파일 일치를 확인한다. [서버 명령 진입점](../apps/agentic-workbench-server/src/main.rs) |

**대화 기록의 기준은 서버 journal이다.** 현재 공유 클라이언트는 사용자 메시지를 로컬 전송 시점에 화면 목록에 넣고, 에이전트 응답은 수신한 이벤트로 합친다. 새 탭에서 같은 기록을 복원하려면 서버의 `userMessage`도 표시해야 한다. 미확인 전송은 별도 상태로 표시하고 확정 대화는 서버 이벤트에서 한 번만 만든다. 같은 run·epoch에서 순번으로 중복을 거르고 `firstRetainedSequence`가 이동하면 만료된 앞부분을 정리한다. 응답 유실 때는 동일 키의 시도 결과를 확인하고, 서버가 바뀌면 자동 재전송을 중단한다. [공유 대화 모델](../packages/workbench-agent-client/src/conversation.ts) · [AW의 보관 기록 처리](../apps/agentic-workbench/src/features/agent-run/model/run-panel-state.ts) · [HTTP 재시도 규칙](../packages/workbench-client/src/call-client.ts)

정적 화면에는 외부 스크립트·CDN을 두지 않는다. HTML과 인증 응답은 `no-store`, 해시 자산은 장기 캐시로 제공한다. CSP는 자체 스크립트·스타일과 실제 루프백 HTTP·WS 주소만 허용하고 프레임 삽입은 차단한다. 에이전트 응답·도구 출력은 첫 버전에서 텍스트로 렌더링한다. 접근 로그에는 요청 식별자와 결과만 남긴다. [기존 응답 헤더 예시](../crates/workbench-server/src/routes/swagger_ui.rs) · [접근 로그 필드](../crates/workbench-server/src/access_log.rs)

## 구현 순서와 인수 기준

1. **정적 배포와 접속 권한.** 배포 바이너리를 임시 데이터 디렉터리로 실행하고 일반 브라우저에서 `/chat/`를 연다. 올바른 코드로만 작업대를 확보하고, 중복 교환·만료된 코드·다른 Origin·다른 대화의 작업대와 티켓 요청은 거절되어야 한다. 변조된 세션 생성 입력도 서버 통합 테스트에서 거절한다. 신규 인증 경로는 OpenAPI와 계약 테스트에 추가한다.
2. **ACP 대화 한 건.** 테스트용 ACP 에이전트로 세션을 만든 후 준비 이벤트 이전에는 전송을 막고, 두 턴의 사용자 메시지·응답이 순서대로 한 번씩 표시되는지 확인한다. 권한 허용과 거절, 에이전트 초기화 실패, 명시적 종료를 일반 브라우저로 검증한다. [기존 HTTP·ACP 통합 시험](../crates/workbench-core/tests/idle_session_http.rs)
3. **복구와 수명.** 응답 스트리밍 중 소켓 단절, 권한 대기 중 새로고침·재인증, journal 일부 만료, 서버 재시작을 각각 시험한다. 같은 서버에서는 같은 실행과 미응답 권한을 복원하고, 종료·만료 후에는 프로세스와 구독이 정리되어야 한다. AW·TUI 및 Swagger UI의 기존 접속도 회귀 검증한다. [기존 공유 클라이언트 통합 시험](../packages/workbench-agent-client/src/client.integration.test.ts)

설계 작성 시점에 공유 채팅 클라이언트의 단위 시험 16개, 해당 클라이언트의 실제 HTTP·WebSocket과 테스트용 ACP 프로세스 통합 시험 1개, Rust `idle_session_http` 묶음 5개가 통과했다. 일반 브라우저 화면과 신규 인증 경로의 검증은 위 구현 단계의 인수 기준이다.
