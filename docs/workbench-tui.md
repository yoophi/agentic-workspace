# AW 터미널 앱

`aw-tui`는 공용 Rust 클라이언트인 `workbench-client`로 실행 중인 AW 서버에 연결한다. Projects 탭에서 프로젝트의 작업 경로와 설명을, Benches 탭에서 작업대의 소유자와 실행 수를, Runs 탭에서 실행 ID와 상태를 확인할 수 있다.

## 실행

저장소 루트에서 다음 명령을 실행한다. `AW_DATA_DIR`에는 연결할 서버의 실제 데이터 디렉터리 절대 경로를 지정한다. 경로 구성 요소에 심볼릭 링크가 있으면 공용 클라이언트가 연결을 거절한다.

```sh
AW_DATA_DIR="/absolute/path/to/aw-data"
cargo run -p aw-tui -- --descriptor "$AW_DATA_DIR/workbench/server/server.json"
```

별도 데이터로 처음 실행하려면 한 터미널에서 아래 명령으로 서버를 시작한다. 다른 터미널에서 위 실행 명령의 `AW_DATA_DIR`에 출력된 경로를 사용한다.

```sh
AW_DATA_DIR="$(mktemp -d)"
AW_DATA_DIR="$(cd "$AW_DATA_DIR" && pwd -P)"
echo "$AW_DATA_DIR"
cargo run -p agentic-workbench-server -- serve --data-dir "$AW_DATA_DIR"
```

## 현재 저장소에서 바로 실행

실행 중인 AW 서버에 연결해 에이전트 선택 화면을 건너뛰고 대화 화면을 연다. `aw`가 PATH에 설치되어 있으면 다음과 같이 실행한다.

```sh
aw --acp codex --model gpt-6.2-sol/medium .
aw --acp codex --new .
aw --acp codex --resume .
```

저장소 소스에서 같은 명령을 실행하려면 `cargo run --locked -p aw-cli -- --acp codex --model gpt-6.2-sol/medium .`을 사용한다. 경로를 생략하면 현재 디렉터리다.

- 기본값과 `--new`는 새 세션을 만든다. `--resume`은 해당 에이전트와 현재 체크아웃에 저장된 가장 최근 세션을 재개한다. 재개할 기록이 없으면 경로와 함께 오류를 표시한다.
- Git 하위 디렉터리에서 실행해도 현재 worktree의 루트가 세션 작업 경로가 된다. 프로젝트 목록에는 기본 체크아웃을 등록하며, 이미 등록되어 있으면 재사용한다. Git 저장소 밖에서는 지정한 디렉터리를 프로젝트와 세션 경로로 사용한다.
- 예시의 모델은 `gpt-6.2-sol`, 추론 강도는 `medium`이다. 모델 ID 자체에 슬래시가 있으면 카탈로그의 정확한 ID를 우선한다. `--model MODEL --effort LEVEL`로 분리해서 지정할 수도 있다. 실제 적용 가능한 설정은 에이전트에 따라 다르다.
- 서버는 `--descriptor`, `AW_SERVER_DESCRIPTOR`, 데스크톱 앱의 기본 데이터 경로 순서로 찾는다. macOS 기본 파일은 `~/Library/Application Support/com.yoophi.agentic-workbench/workbench/server/server.json`이다.

## 새 세션 만들기

Projects에서 프로젝트를 열거나 Benches에서 작업대를 선택한 뒤 `n`을 누른다. AW 서버에 등록된 에이전트 목록에서 `↑` / `↓`로 Codex 등 원하는 에이전트를 고르고 `Enter`를 누른다. 해당 작업 경로에 새 세션이 열리고 `Ready`가 표시되면 첫 프롬프트를 보낼 수 있다. 선택 화면에서 `Esc`를 누르면 생성 전에 돌아간다.

## 세션 재개와 대화

1. Projects에서 프로젝트를 선택해 `Enter`를 누른 뒤 `s`로 해당 작업 경로의 저장 세션을 조회한다. 별도 worktree는 Benches에서 해당 작업대를 선택하고 `s`를 누른다.
2. 제공자와 제목을 확인해 세션을 선택하고 `Enter`를 누른다. 서버가 ACP `session/load`를 완료하면 하단에 `Ready`가 표시된다. 제공자의 세션 로드가 실패하면 대화에 오류가 표시된다.
3. 프롬프트를 입력하고 `Enter`로 전송한다. 대화 기록은 세션 테두리 없이 전체 너비를 사용한다. 전송한 프롬프트에는 줄 전체에 배경색이 적용되며, 응답은 별도 이름표 없이 도착하는 대로 Markdown으로 표시된다. 제목, 강조, 목록, 코드 블록, 표를 터미널에서 읽을 수 있으며 사용자 입력과 오류 메시지는 원문으로 표시된다. 권한 요청이 오면 `F2`를 누르고 표시된 번호로 허용 또는 거절을 선택한다.
4. `Esc`로 목록에 돌아간다. 이미 열린 세션은 Runs 탭 또는 프로젝트 상세의 실행 행에서 `Enter`로 다시 열 수 있다. 서버에 보관된 실행 이벤트를 재생하고 이후 응답을 이어서 표시한다. 보관 기간을 지난 이벤트가 있으면 대화에 표시한다.

저장 세션 목록의 각 행은 AW 서버 기준으로 `busy`(응답 처리 또는 권한 대기), `idle`(실행 중이며 입력 대기), `not running`(활성 실행 없음)을 표시한다. 연결 오류나 구버전 서버로 상태를 확인할 수 없으면 `unknown`을 표시한다. 목록을 열어 둔 동안에도 5초마다 갱신된다.

저장 세션은 서버가 해당 디렉터리에서 찾은 Codex, Claude Code, Pi, Kiro 세션이다. 재개에는 해당 ACP 제공자의 인증과 세션 로드 지원이 필요하다. 이전 대화 중 재개 시 표시되는 범위는 제공자가 로드할 때 보내는 이벤트와 서버에 남은 실행 기록에 따른다.

도구 호출은 같은 호출 ID의 한 행에서 대기(○ Pending), 실행(● Running), 완료(✓ Ran) 또는 실패(× Failed)로 갱신된다. 완료를 받기 전에 세션이 끝나면 해당 행에 `Ended without result`가 표시된다. 첫 줄에는 실행 상태와 명령 또는 도구 이름이 표시되고, 아래에는 출력 미리보기가 붙는다. 기본 화면에는 연속 호출 중 최근 세 개와 호출당 상세 출력 세 줄이 보인다. Ctrl+T를 누르면 보관 중인 호출과 출력을 펼치며 다시 누르면 접는다.

## 조작

| 키 | 동작 |
| --- | --- |
| Tab / Shift+Tab | 다음 / 이전 탭 |
| ↑ / ↓ 또는 k / j | 이전 / 다음 항목 선택 |
| Enter / o | 프로젝트 상세, 작업대의 저장 세션 목록 또는 선택한 실행 열기 |
| n | 프로젝트 상세나 Benches에서 새 세션의 에이전트 선택 |
| s | 프로젝트 상세나 Benches에서 저장 세션 목록 열기 |
| Enter | 저장 세션 목록에서 재개, 대화 입력란에서 프롬프트 전송 |
| ← / →, Home / End | 글자 단위 이동, 입력 줄 처음과 끝으로 이동 |
| Backspace / Delete | 커서 앞이나 뒤의 글자 삭제 |
| `/` 또는 `/ex` 입력 후 Tab | 프롬프트를 `/exit`로 자동완성 |
| `/exit` 입력 후 Enter | TUI 종료 및 이번 실행에서 열었던 세션 정리 |
| Alt+Enter | 현재 커서 위치에 줄바꿈 삽입 |
| Ctrl+End | 최신 응답으로 복귀해 새 출력을 따라가기 |
| Page Up / Page Down | 대화 기록 스크롤 |
| F2 → 번호 | 권한 요청의 응답 선택 |
| Esc | 상세 화면에서 기존 선택을 유지하고 목록으로 복귀. 목록에서는 앱 종료 |
| r | 서버에서 목록 다시 읽기 |
| q / Ctrl+C | 목록에서 q로 종료. Ctrl+C는 어느 화면에서나 종료 |

프로젝트 상세 화면에는 작업 경로와 설명, 같은 경로에 열린 작업대와 그 실행 상태가 표시된다.

목록은 5초마다 갱신된다. 서버와 연결이 끊기면 마지막으로 읽은 목록에 오류 상태를 표시하고 다음 갱신 때 다시 연결한다. 대화 화면에서 `Esc`로 돌아가면 실행은 계속된다. TUI를 종료하면 이번 실행에서 생성·재개했거나 대화 화면으로 열었던 세션을 모두 종료한다. 목록에서 보기만 한 세션은 계속 실행된다.


대화에서 Page Up을 누르면 그 시점의 기록을 읽을 수 있다. 읽는 동안 새 응답은 계속 수신하며, Ctrl+End를 누르거나 Page Down으로 맨 아래에 도달하면 최신 내용이 표시된다.

## 검증

격리된 임시 서버와 테스트용 ACP 에이전트를 사용하는 터미널 통합 테스트는 Python 3와 tmux가 설치된 환경에서 실행한다.

```sh
cargo build --locked -p aw-tui -p aw-cli -p agentic-workbench-server
python3 apps/aw-tui/tests/session_smoke.py
```
