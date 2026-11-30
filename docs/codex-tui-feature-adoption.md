# Codex TUI에서 AW TUI로 가져올 기능

AW에서는 **프롬프트 기록 복원과 권한 요청 상세 보기**를 다음 작업으로 추천한다. 둘 다 지금 사용하는 ACP 이벤트와 TUI 입력 상태로 구현할 수 있다. 대화가 길어졌을 때 필요한 검색과 파일 변경 비교는 기록 보존 범위와 제공자별 데이터 차이까지 고려해야 한다. 조사 기준은 [openai/codex 커밋 39e7013](https://github.com/openai/codex/tree/39e7013b3fe7639f6f64e5dd3c0f9ed16729dc4c/codex-rs/tui/src)이다.

## 이번 변경에 적용한 방식

| Codex의 방식 | AW에서 적용한 범위 |
| --- | --- |
| 입력 영역의 배경과 커서 위치를 별도로 관리한다. [ChatComposer](https://github.com/openai/codex/blob/39e7013b3fe7639f6f64e5dd3c0f9ed16729dc4c/codex-rs/tui/src/bottom_pane/chat_composer.rs) | 프롬프트 영역을 색으로 구분한다. 한글과 결합 문자를 터미널 열 너비로 계산해, 줄이 넘어가거나 여러 줄을 붙여넣어도 현재 편집 위치에 커서를 표시한다. 방향키와 Home·End로 이동하고 Alt+Enter로 여러 줄을 편집한다. |
| 실행 중인 명령의 상태와 출력 미리보기를 한 항목에서 갱신한다. [ExecCell](https://github.com/openai/codex/blob/39e7013b3fe7639f6f64e5dd3c0f9ed16729dc4c/codex-rs/tui/src/exec_cell/render.rs) | ACP 도구 호출 ID가 같으면 기존 항목의 상태를 갱신한다. 경로는 최대 세 개와 나머지 개수로 표시하고, ID가 없는 호출은 각각 기록한다. |
| 대화 기록에 메시지, 실행 활동, 경고 등 유형별 표현을 사용한다. [HistoryCell](https://github.com/openai/codex/tree/39e7013b3fe7639f6f64e5dd3c0f9ed16729dc4c/codex-rs/tui/src/history_cell) | 에이전트 답변은 Markdown으로, ACP 터미널 이벤트·진단·오류·계획은 별도 제목과 여러 줄 본문으로 표시한다. 터미널 이벤트에는 서버가 전달한 메시지를 사용한다. |
| 이전 기록을 살펴보는 위치와 최신 출력 추적 상태를 따로 관리한다. [Codex 기록 북마크](https://github.com/openai/codex/blob/39e7013b3fe7639f6f64e5dd3c0f9ed16729dc4c/codex-rs/tui/src/transcript_view/bookmark.rs) | Page Up으로 현재 대화 기록을 고정한다. 새 이벤트는 계속 수신하고 Ctrl+End로 최신 출력에 복귀한다. |

## 다음 이식 후보

| 순서 | 기능과 사용자 효과 | AW 구현 지점과 제약 | 완료 기준 |
| --- | --- | --- | --- |
| 1 | **프롬프트 기록 탐색**. 이전 명령을 불러와 한두 단어만 바꿔 다시 보낼 수 있다. [Codex 입력 기록](https://github.com/openai/codex/blob/39e7013b3fe7639f6f64e5dd3c0f9ed16729dc4c/codex-rs/tui/src/bottom_pane/chat_composer_history.rs) | 세션별로 전송한 프롬프트부터 보관한다. 위·아래 키로 탐색할 때 입력 중인 초안을 별도로 보존한다. 디스크 저장과 세션 간 검색은 별도 결정이 필요하다. | 이전 입력 두 개를 순서대로 탐색한 다음 현재 초안으로 복귀한다. 탐색만으로 서버 요청이 발생하지 않는다. |
| 2 | **권한 요청 상세 보기**. 실행할 작업과 가능한 결정을 좁은 터미널에서도 끝까지 읽을 수 있다. [Codex 승인 화면](https://github.com/openai/codex/blob/39e7013b3fe7639f6f64e5dd3c0f9ed16729dc4c/codex-rs/tui/src/bottom_pane/approval_overlay.rs) | 기존 F2 흐름에 스크롤 가능한 본문과 방향키 선택을 추가한다. ACP의 제목·입력·선택지 ID를 사용하고, 거절 옵션도 실제 제공자가 보낸 값을 사용한다. | 긴 요청과 열 개 이상의 선택지를 탐색하고 선택한 ID 하나만 전송한다. 상세 보기를 닫으면 요청은 대기 상태로 남는다. |
| 3 | **대화 기록 검색**. 긴 도구 실행 뒤에도 이전 오류와 답변을 찾을 수 있다. [Codex 기록 검색](https://github.com/openai/codex/blob/39e7013b3fe7639f6f64e5dd3c0f9ed16729dc4c/codex-rs/tui/src/transcript_view/search.rs) | AW가 현재 보유한 대화 기록을 대상으로 시작한다. 화면 줄 번호 대신 항목과 문자 위치를 사용해야 창 크기가 바뀌어도 검색 위치를 유지할 수 있다. 오래된 출력이 잘린 경우 검색 범위를 표시한다. | 한글 검색어의 이전·다음 결과로 이동하고 취소하면 원래 스크롤 위치와 프롬프트를 복원한다. |
| 4 | **파일 변경 상세 보기**. 도구가 수정한 경로에서 추가·삭제된 줄까지 확인한다. [Codex diff 렌더러](https://github.com/openai/codex/blob/39e7013b3fe7639f6f64e5dd3c0f9ed16729dc4c/codex-rs/tui/src/diff_render.rs) | ACP가 전달한 파일 변경의 diff·바이너리·잘림 정보를 사용한다. 경로만 있는 제공자는 경로와 상태까지만 표시한다. 좁은 화면에서는 단일 열로 보여준다. | 추가·삭제 기호가 색 없이도 구분되고, 바이너리 및 부분 diff가 완전한 텍스트 변경처럼 표시되지 않는다. |

검증은 기존 [터미널 통합 테스트](../apps/aw-tui/tests/session_smoke.py)의 격리된 AW 서버와 ACP 에이전트를 활용한다. 키 입력·재접속은 실제 TUI에서, 셀 너비·색·좁은 화면 배치는 Ratatui 버퍼 테스트에서 확인할 수 있다.
