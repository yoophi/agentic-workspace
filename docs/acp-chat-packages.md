# ACP 채팅 패키지

데스크톱 앱에 ACP 에이전트 채팅을 붙일 때 쓰는 crate와 npm 패키지를 정리한다. Fluffy 시리즈와 box.md, MA가 같은 소스를 쓴다.

## 구성

```mermaid
flowchart LR
  subgraph app[데스크톱 앱]
    ui["workbench-agent-chat/ui<br/>화면 컴포넌트"] --> hook["workbench-agent-chat<br/>useAgent"]
    hook --> session["workbench-agent-client<br/>세션·권한 상태"]
    session --> http["@yoophi/workbench-client<br/>HTTP·WebSocket"]
    shell["workbench-desktop-client<br/>AgentWindows"] --> life["workbench-lifecycle<br/>서버 탐색·기동·확인"]
  end
  shell -- 창 토큰 --> hook
  http --> server[agentic-workbench-server]
  life --> server
  server --> acp["acp-agent-core<br/>ACP 에이전트 실행"]
```

| 패키지 | 종류 | 맡는 일 |
|---|---|---|
| `acp-agent-core` | crate | ACP 에이전트 프로세스와 세션 실행. 서버가 쓴다 |
| `workbench-protocol` | crate | 서버와 클라이언트의 wire 계약 |
| `workbench-lifecycle` | crate | 서버 탐색, 기동, 신원 확인, operation 호출 |
| `workbench-desktop-client` | crate | 창별 토큰과 임대, 종료 처리 |
| `@yoophi/workbench-client` | npm | 계약 타입과 HTTP·WebSocket 클라이언트 |
| `@yoophi/workbench-agent-client` | npm | UI 프레임워크 없는 에이전트 세션 |
| `@yoophi/workbench-agent-chat` | npm | React hook, 보조 함수, `./ui` 컴포넌트 |

`workbench-lifecycle`은 `workbench-host`에서 클라이언트가 쓰는 모듈만 떼어 낸 crate다. 전에는 채팅만 붙이는 앱도 SQLite와 HTTP 서버까지 빌드했다. `workbench-host::lifecycle`의 기존 경로는 재수출로 유지한다.

## 앱에 남기는 것

공통 코드는 패키지에 두고, 앱마다 다른 것만 앱에 둔다.

- 첫 메시지에 붙이는 안내문(`intro`)과 그 안내문을 찾는 정규식
- 문서를 구분하는 `sessionKey`, 작업 폴더 `cwd`, 자기 MCP 서버 주소
- `storagePrefix`: 저장된 대화와 모델 선택의 키이므로 앱 이름을 바꿔도 그대로 둔다
- 답변을 그리는 Markdown 렌더러와 `agent-*` 클래스의 CSS
- Tauri command `agent_connection`과 창 종료 hook

사용 예는 [`workbench-agent-chat`](../packages/workbench-agent-chat/README.md)과 [`workbench-desktop-client`](../crates/workbench-desktop-client/README.md)의 README에 있다.

## Fluffy에서 가져온 것

| 출처 | 패키지에 넣은 것 |
|---|---|
| Canvas, DAG | 여러 첨부를 하나씩 빼는 `useMentions` |
| Docs | 답변 실패 시 첨부 복원, 외부 입력 ref, 한 화면의 여러 상태 표시줄, 페이지 origin 검사와 테스트 |
| Mind, Docs | 사용량 고리(`AgentBar`의 `ring`), `AgentModels` |
| GitHub | 도구 호출 묶기(`toolCalls`)와 표시, Codex directive 분리(`separateDirectives`) |
| Agent Work Summary | 응답 중단 `stop()`, 문서가 바뀔 때만 다시 시작하는 `useGeneration` |

## 서브모듈로 쓰기

`package.json`의 `exports`는 저장소 안에서 `src`를 가리키므로 따로 빌드하지 않는다. `pnpm-workspace.yaml`에 세 npm 패키지의 경로를 넣고 `workspace:*`로 의존한다. Rust는 `workbench-desktop-client`를 path 의존성으로 넣는다.

새 앱의 개발 서버 포트는 `crates/workbench-host/src/http.rs`의 `WEBVIEW_ORIGINS`에도 추가해야 한다. 빠지면 개발 모드에서만 연결이 거절된다.

## 공개하기

게시용 `dist`는 `prepack`이 만들고 `publishConfig.exports`가 `src` 대신 가리킨다. 게시 전에 아래 명령으로 확인한다. 어느 것도 업로드하지 않는다.

```sh
pnpm --filter "@yoophi/workbench-client" --filter "@yoophi/workbench-agent-client" --filter "@yoophi/workbench-agent-chat" exec pnpm pack --pack-destination /tmp/acp-chat
cargo package -p acp-agent-core -p workbench-protocol -p workbench-lifecycle -p workbench-desktop-client
```

의존 순서대로 게시한다.

1. GitHub Packages(npm): `workbench-client` → `workbench-agent-client` → `workbench-agent-chat`. `workspace:*`를 버전으로 바꾸도록 반드시 `pnpm publish`를 쓴다.
2. crates.io: `workbench-protocol` → `workbench-lifecycle` → `workbench-desktop-client`. `acp-agent-core`는 순서와 무관하다.

npm 패키지는 npmjs.com이 아니라 GitHub Packages에 올린다. 게시에는 `write:packages` 권한이 있는 토큰이 필요하다. 처음 게시한 패키지는 비공개일 수 있으니 GitHub의 패키지 설정에서 공개로 바꾼다. 공개 패키지도 설치하려면 `read:packages` 토큰으로 인증해야 한다. 쓰는 프로젝트의 `.npmrc`에는 아래처럼 적고, 토큰은 환경 변수로 넘긴다.

```ini
@yoophi:registry=https://npm.pkg.github.com
//npm.pkg.github.com/:_authToken=${GITHUB_TOKEN}
```

crates.io의 버전은 지우거나 덮어쓸 수 없다. 버전은 앱의 CALVER와 별개로 SemVer를 쓴다.

공개하는 crate 4개와 npm 패키지 3개는 MIT 라이선스이고, 각 디렉터리에 `LICENSE`가 있다. 저장소의 나머지는 루트 `LICENSE`를 따르며 사용을 허락하지 않는다.

## 제한

- 서버 실행 파일은 패키지에 없다. Agentic Workbench를 설치하거나 [Homebrew로 서버만 설치](agentic-workbench-server-homebrew.md)해야 한다.
- 데스크톱 crate는 macOS와 Linux만 지원한다.
- 화면 문구는 한국어이고 CSS는 제공하지 않는다.
