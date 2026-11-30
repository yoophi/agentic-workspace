# AW TUI와 데스크톱 앱의 세션 기능 대조

앱 경로는 별도 표기가 없으면 `apps/agentic-workbench/src/` 기준이다. 판정은 변경 전 코드 기준이다.

| 사용자 기능 | 판정 | 근거 파일 및 동작 차이 | 완료 기준 |
| --- | --- | --- | --- |
| 프로젝트·작업대·실행 탐색, 5초 갱신과 연결 오류 | 부분 | `app/App.tsx`는 프로젝트와 오류를 표시하지만 수동 갱신한다. `features/agent-run/ui/worktree-agent-run-area.tsx`는 작업 경로별 패널을 제공한다. | 등록된 프로젝트와 선택한 작업 경로의 실행을 5초마다 갱신하고 연결 실패를 표시한다. |
| 에이전트 선택, 새 세션 또는 저장 세션 재개 | 있음 | `features/agent-run/ui/agent-run-panel.tsx`, `entities/agent-run/api/agent-run-repository.ts`의 새 세션·재사용 선택과 provider session ID 전달 | 기존 세션 선택 동작 유지 |
| 저장 세션별 busy·idle·not running·unknown | 없음 | `features/agent-run/model/session-label.ts`은 제목·메시지 수·시각만 표시한다. | 경로·에이전트·providerSessionId를 대조하고 실패·구버전은 unknown으로 표시한다. |
| 실행 다시 열기와 이벤트 재생·누락 안내 | 부분 | `features/agent-run/ui/agent-run-runtime-host.tsx`와 `features/agent-run/model/agent-run-controller.ts`는 replay와 gap을 받지만 대화에는 누락 안내가 없다. | 남은 기록을 보여 주고 gap이 있으면 대화에서 알린다. |
| 답변 Markdown, 입력과 오류 원문 | 있음 | `features/agent-run/ui/agent-run-panel.tsx`의 RunEventItem, `features/agent-run/ui/agent-run-markdown.tsx` | 오류 줄바꿈은 아래 기록 표시에서 검증 |
| 호출 ID 병합, ID 없는 호출 보존, 경로 축약 | 부분 | `entities/agent-run/model/format.ts`는 ID로 병합하지만 실행 경계를 확인하지 않는다. `features/agent-run/ui/agent-run-panel.tsx`의 ToolStep은 모든 경로를 출력한다. | 같은 실행·ID만 병합하고 경로 세 개와 나머지 개수를 표시한다. |
| 터미널·진단·오류·계획 | 부분 | `entities/agent-run/model/format.ts`가 서버 메시지를 보관하지만 RunEventItem은 터미널 제목을 생략하고 시스템 메시지 줄바꿈을 접는다. | 각 제목과 여러 줄 원문이 화면에 표시된다. |
| 이전 기록 위치 고정, 최신 출력 복귀 | 부분 | `features/agent-run/ui/agent-run-panel.tsx`의 VirtualizedRunTimeline이 하단을 추적한다. `components/ui/scroll-button.tsx`는 연결되지 않았다. | 위로 스크롤하면 고정되고 버튼 또는 맨 아래 스크롤로 추적을 재개한다. |
| 여러 줄 입력·한글·결합 문자·이전 프롬프트 | 있음 | `features/agent-run/ui/agent-run-panel.tsx`의 네이티브 textarea와 `features/agent-run/model/run-panel-state.ts`의 기록·초안 복원 | 기존 편집기 사용 |
| 권한 응답 | 있음 | `features/agent-run/ui/permission-request-dialog.tsx`와 패널의 respondAgentPermission | 기존 승인·거절 유지 |
| 모델·추론 강도 | 있음 | `features/agent-run/ui/agent-run-panel.tsx`가 에이전트가 광고한 modelId·effortId를 전달한다. | 기존 선택 유지 |
| CLI의 새 세션(기본·--new), 최근 세션(--resume), --model·--effort, Git 하위 경로와 프로젝트 재사용 | 부분 | `apps/aw-tui/src/launch.rs`가 Git 루트·기본 체크아웃과 프로젝트를 결정한다. 앱은 저장 세션을 조회하지만 `worktree-agent-run-area.tsx`는 CLI의 열린 실행을 열지 않는다. | 프로젝트의 해당 worktree에서 CLI 실행을 찾아 같은 대화를 계속한다. |
| 목록으로 복귀·종료 | 있음 | `app/App.tsx`와 `apps/agentic-workbench/src-tauri/src/infrastructure/window_lifecycle.rs`에서 탐색·창 닫기를 제공한다. TUI는 이번 실행에서 연 세션을 종료하고 앱은 창 수명 규칙을 따른다. | 각 클라이언트의 종료 동작 유지 |
