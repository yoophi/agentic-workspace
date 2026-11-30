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

## 조작

| 키 | 동작 |
| --- | --- |
| Tab / Shift+Tab | 다음 / 이전 탭 |
| ↑ / ↓ 또는 k / j | 이전 / 다음 항목 선택 |
| Enter / o | Projects 탭에서 선택한 프로젝트 상세 화면 열기 |
| Esc | 상세 화면에서 기존 선택을 유지하고 목록으로 복귀. 목록에서는 앱 종료 |
| r | 서버에서 목록 다시 읽기 |
| q, Ctrl+C | 터미널 앱 종료 |

프로젝트 상세 화면에는 작업 경로와 설명, 같은 경로에 열린 작업대와 그 실행 상태가 표시된다.

목록은 5초마다 갱신된다. 서버와 연결이 끊기면 마지막으로 읽은 목록에 오류 상태를 표시하고 다음 갱신 때 다시 연결한다. 이 버전은 조회 전용이며 앱을 종료해도 서버와 실행 중인 작업은 계속 동작한다.
