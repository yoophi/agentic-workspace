# aw-mini

작업 폴더를 선택하고 입력창에서 에이전트와 모델을 고른다. 첫 메시지를 보내면 해당 폴더에서 세션을 연다. Enter로 보내고 Shift+Enter로 줄을 바꾼다. 상태줄 왼쪽에는 세션 상태, 오른쪽에는 공급자가 보고한 컨텍스트 사용량이 표시된다.

## 실행

이 워크스페이스에서 다음 명령으로 의존성을 설치하고 macOS 앱을 빌드할 수 있다.

```sh
pnpm --filter @yoophi/aw-mini... install
pnpm -C apps/aw-mini tauri build --debug --bundles app
open target/debug/bundle/macos/aw-mini.app
```

기존 AW 서버와 공급자 인증을 사용한다. 서버 실행 파일은 AW의 탐색 규칙과 설치된 Agentic Workbench 앱에서 찾는다. 다른 설치 위치는 환경 변수 `AW_WORKBENCH_SERVER_PATH`로 지정한다.

## 채팅 요소와 검증 입력

| 요소 | 표시 조건과 확인 동작 |
|---|---|
| Chat · Message | 사용자 프롬프트와 에이전트 응답이 같은 스레드에 순서대로 쌓인다. |
| Model Selector · Prompt Input | 작업 폴더를 고른 뒤 서버 카탈로그의 에이전트와 모델을 선택하고 첫 메시지를 보낸다. |
| Suggestion · File Tree | 제안 문구를 초안에 채우고 선택한 폴더 안의 파일 경로를 추가한다. |
| Queue · Confirmation | 실행 중에 다음 요청을 입력하고, 권한 요청 이벤트의 선택지로 승인하거나 거절한다. |
| Chain of Thought · Reasoning | 도구 호출과 파일 접근을 펼친다. 진행 설명은 상태줄 가운데에 일반 텍스트로 잠시 나타났다가 위로 사라진다. |
| Plan · Task · Subagent | 계획 업데이트의 항목별 상태, 위임 도구의 실행 상태를 확인한다. |
| Checkpoint · Context | 완료된 턴의 시작 위치로 이동하고 사용량 이벤트에 따라 상태줄 수치가 바뀌는지 확인한다. |
| Inline Citation · Sources | 답변에 담긴 웹 링크를 확인하고 응답별 참조 목록을 펼친다. |
| Tool · Terminal | 같은 호출 ID의 진행·완료 이벤트를 합치고 명령 출력을 펼친다. 파일 읽기와 변경 패치는 구문 강조로 확인한다. |
| Test Results · Stack Trace | Jest/Vitest JSON 결과의 assertionResults와 오류 메시지의 실제 스택 프레임을 펼친다. |

## 검증

Codex와 GPT-6.2-Sol을 선택한 별도 데스크톱 창에서 임시 폴더의 파일명을 물었고, 후속 턴에서 확장자를 뺀 파일명을 확인했다. 권한 거절, 대기열 중복 전송 방지, 폴더 교체, 조건부 출력은 앱 테스트의 이벤트 입력으로 검증한다. Storybook에는 대화 출력, 모델 선택기, 시작 화면이 있다.

```sh
pnpm -C apps/aw-mini check-types
pnpm -C apps/aw-mini test
pnpm -C apps/aw-mini storybook
```
