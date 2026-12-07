# AW TUI의 로컬 서버 시작 정책

**제안** — 사용자가 기본 로컬 환경에서 대화형 `aw-tui`나 `aw --acp …`를 실행하면, 기존 서버에 연결하고 부재가 확인된 경우 서버를 시작해 같은 명령을 이어간다. 반면 `--descriptor` 또는 `AW_SERVER_DESCRIPTOR`로 특정 인스턴스를 지정한 경우와 스크립트용 CLI는 기존 서버에만 연결하는 편이 적합하다. 자동 시작을 출시할 조건은 서버 실행 파일을 신뢰할 수 있는 위치에서 찾을 수 있고, TUI가 열려 있는 동안 서버 수명을 관리할 수 있는 것이다.

## 현재 동작과 실측

2026-11-30 macOS arm64의 로컬 개발 빌드에서 확인했다. 같은 연결 실패라도 어떤 화면으로 진입하는지에 따라 동작이 다르다.

| 실험 | 관측 결과 |
|---|---|
| 서버가 없는 임시 경로를 지정해 대화형 터미널에서 `aw --acp codex …` 실행 | 대화 화면이 뜨기 전에 `server unavailable`과 경로를 출력하고 종료 코드 1을 반환했다. |
| 같은 경로에 `aw-tui` 목록 화면 열기 | 오류와 재시도 상태를 표시했다. 서버 파일은 생기지 않았다. 나중에 별도로 서버를 시작하자 TUI를 다시 실행하지 않아도 연결됐다. 목록 갱신 주기는 5초다. |
| 빈 데이터 디렉터리에 서버 `ensure`를 동시에 3회 호출 | 세 호출이 모두 성공했고 같은 인스턴스 ID를 받았다. |
| TUI에서 목록만 열고 서버 상태 조회 | 서버는 `serving`, 연결 유지용 임대(lease)는 0이었다. 별도 서버의 유휴 시간을 3초로 줄인 실험에서도 목록을 보는 동안 서버가 정상 종료됐고 TUI는 연결 끊김을 감지했다. 제품 기본 유휴 시간은 10분이다. |

각 실험은 임시 데이터 디렉터리와 전용 터미널에서 수행했다. 연결을 시험하기 위해 실제 에이전트에 프롬프트를 보내는 단계는 필요하지 않았다. [TUI 진입과 갱신](../apps/aw-tui/src/lib.rs) · [직접 대화 준비](../apps/aw-tui/src/launch.rs) · [CLI 종료 코드](../apps/aw-cli/src/main.rs) · [유휴 타이머](../crates/workbench-host/src/lifecycle/monitor.rs) · [서버 종료 판정](../crates/workbench-core/src/application/server_control.rs)

## 두 정책의 장단점

| 판단 기준 | 서버 자동 시작 후 TUI 기동 | 오류를 표시하고 종료 |
|---|---|---|
| 첫 실행과 재방문 | 터미널 명령 하나로 대화를 연다. 데스크톱을 쓰지 않거나 유휴 종료 후 돌아온 사용자에게 편하다. | 서버 프로세스의 존재를 알고 별도 명령을 실행해야 한다. 오류에 복사 가능한 복구 명령을 넣으면 부담이 줄어든다. |
| 시작 시간과 실패 진단 | 이미 떠 있으면 재사용한다. 처음에는 서버 준비를 기다려야 하고, 실행 파일 누락·잠금 대기·저장 형식 오류를 각각 설명해야 한다. | 접속 실패를 빠르게 반환한다. 서버를 직접 실행해 시작 로그를 볼 수 있다. 단, 하나의 `unavailable` 메시지만으로는 경로 오류와 실제 중지를 구별하기 어렵다. |
| 데이터와 운영자의 의도 | 기본 사용자 데이터에 프로세스·잠금·로그가 생긴다. 명시 경로의 오타나 의도적으로 멈춘 인스턴스까지 자동 처리하면 엉뚱한 작업대를 열거나 점검을 방해할 수 있다. | 지정한 대상과 중지 상태를 존중한다. CI, 진단, 여러 개발 인스턴스를 함께 쓸 때 종료 코드를 처리하기 쉽다. |
| 배포와 유지보수 | CLI와 호환되는 서버 실행 파일을 찾는 규칙, 동시 시작, 시작 시간 제한, 유휴 종료까지 제품이 책임진다. | TUI만 설치할 수 있고 서버 설치·버전·기동 시점을 따로 관리할 수 있다. 그 조합을 맞추는 비용은 운영자에게 간다. |

AW 데스크톱의 외부 서버 경로에는 이미 `ensure`가 있다. 시작 잠금으로 경쟁을 직렬화하고, 기존 서버의 신원·프로토콜·저장 형식·준비 상태를 확인한다. 소유 잠금이 비어 있으면 남은 descriptor를 정리하고 별도 프로세스 그룹으로 서버를 시작한다. 기본 시작 잠금 대기와 준비 대기는 각각 최대 20초다. 반면 독립 Rust 클라이언트의 기존 계약은 자동 기동을 제외한다. 따라서 TUI 진입부에서 서버 명령을 재사용하는 것이 변경 범위가 작다. [서버 기동 구현](../crates/workbench-host/src/lifecycle/ensure.rs) · [서버 신원·호환 검증](../crates/workbench-host/src/lifecycle/client.rs) · [CLI 명세 FR-003](../specs/047-rust-client-cli/spec.md)

## 다른 도구의 선택

- **tmux는 세션을 만드는 명령에 자동 시작을 연결한다.** 기본 설정에서 인자 없이 `tmux`를 실행하면 `new-session`이 선택되고 필요한 서버도 시작된다. `-N`을 주면 평소 서버를 시작하는 명령도 기존 서버에만 연결한다. 기본값에서는 마지막 세션이 사라질 때 서버가 종료된다. 대화형 진입을 한 명령으로 제공하면서 자동화 호출자가 서버 시작을 억제할 수 있는 사례다. [tmux 매뉴얼의 실행 옵션](https://man.openbsd.org/tmux#N) · [서버 수명 설명](https://man.openbsd.org/tmux#start-server)
- **Docker는 연결 오류 진단과 명시적 시작 명령을 제공한다.** 공식 문서는 연결 실패 원인으로 데몬 중지와 다른 호스트에 대한 접속 실패를 구분한다. Docker Desktop 사용자는 `docker desktop start`로 직접 시작할 수 있고 `--timeout`으로 대기 한도를 정할 수 있다. AW에서도 사용자가 특정 descriptor를 지정했다면 그 경로와 실패 이유를 알려 주는 편이 잘못된 대상을 선택한 상황을 진단하기 쉽다. [Docker 데몬 연결 진단](https://docs.docker.com/engine/daemon/troubleshoot/#unable-to-connect-to-the-docker-daemon) · [Docker Desktop 시작 명령](https://docs.docker.com/reference/cli/docker/desktop/start/)

## AW에 적용할 때의 경계

1. **기동 권한을 진입점에서 정한다.** 기본 로컬 대화형 실행에만 자동 시작을 허용하고, 필요하면 `--no-start-server` 같은 명시적 차단 옵션을 제공한다. 이 옵션은 제안이다. 명시한 descriptor가 없거나 잘못됐을 때는 해당 경로와 복구 방법을 표시한다. `aw server status` 같은 조회가 서버를 되살리면 점검 결과 자체가 바뀐다. 현재 옵션 파서는 명령줄·환경 변수·기본 경로 중 선택한 결과만 저장하므로, 정책을 적용하려면 경로의 출처도 보존해야 한다. [옵션 해석](../apps/aw-tui/src/launch.rs) · [조회 명령 계약](../docs/workbench-rust-client-cli.md)
2. **서버 부재와 접속 실패를 구분한다.** 신원·권한·버전 문제에는 원인을 표시하고 다른 서버로 우회하지 않는다. 명시적 정지 처리 중인 서버는 운영자가 끝내려는 대상일 수 있다. 현재 `ensure`는 잠금이 풀릴 때까지 기다렸다 새 서버를 시작할 수 있으므로, 그 동작을 어느 경우에 허용할지 정한다. 기존 서버 연결을 먼저 시도하면 서버 바이너리가 없는 TUI 전용 설치도 계속 쓸 수 있다. 시작이 필요할 때는 번들·명시 경로·개발 산출물에서 서버 바이너리를 찾고, 찾지 못하면 수동 기동 명령을 안내한다. [동시 시작과 정지 중 동작](../crates/workbench-host/src/lifecycle/ensure.rs) · [데스크톱 실행 파일 탐색](../crates/workbench-desktop-client/src/lib.rs) · [macOS 번들 구성](../scripts/build-aw-release.sh)
3. **TUI의 수명과 공유 서버의 수명을 분리한다.** 자동 기동한 TUI가 서버를 사용 중이면 `clientKind=cli` 임대를 획득·갱신하고, 종료할 때 반납하는 방식을 권한다. 서버의 유휴 종료는 서버가 판단한다. TUI 종료 시 서버 전체를 멈추면 같은 서버의 데스크톱과 다른 터미널도 끊긴다. TUI가 열어 둔 run을 정리하는 현재 동작은 별개다. 실행 도중 서버를 잃었을 때는 목록을 재조회하되, 갱신 타이머가 서버를 계속 재기동하거나 이전 프롬프트를 재전송하지 않게 한다. [임대 종류와 계약](../crates/workbench-protocol/src/operations/lease.rs) · [데스크톱 임대 갱신](../crates/workbench-desktop-client/src/lib.rs) · [TUI 종료 시 run 정리](../apps/aw-tui/src/lib.rs)

## 지금 사용할 수 있는 기동 방법

저장소 루트에서 아래 두 명령을 순서대로 실행하면 데스크톱 앱을 열지 않고 기본 데이터 디렉터리의 서버를 준비한 뒤 TUI에 들어갈 수 있다. 첫 명령은 실행 중인 호환 서버를 재사용한다. [서버 명령 구현](../apps/agentic-workbench-server/src/main.rs) · [TUI 실행 문서](workbench-tui.md)

```sh
cargo run --locked -p agentic-workbench-server -- ensure --data-dir "$HOME/Library/Application Support/com.yoophi.agentic-workbench" &&
  cargo run --locked -p aw-tui
```
