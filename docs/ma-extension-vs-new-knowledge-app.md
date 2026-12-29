# MA 확장과 신규 Knowledge Workbench 앱 비교

> 작성 기준: 2026-08-17 조사. 이후 MA에 ACP 에이전트 채팅이 추가되어(#244), main 기준으로 사실과 달라진 서술은 고쳤다. 비교 판단과 권장안은 조사 당시 것이다.

## 조사 목적

Markdown을 원본 데이터로 유지하면서 지식 그래프와 ACP 기반 에이전트 채팅을 결합하는 통합 지식 관리 앱을 만들 때, 다음 두 선택지를 비교한다.

1. 기존 `markdown-annotator`(MA)를 제품 기반으로 확장한다.
2. `agentic-workspace` 모노레포에 독립 앱을 만들고 필요한 공용 모듈을 재사용한다.

결론부터 말하면 **독립 앱을 만들고 MA와 AW가 사용하는 공용 패키지를 재사용하는 방식**을 권장한다. MA 앱을 확장하는 방식은 짧은 기술 검증에는 빠르지만, 목표 제품의 도메인과 저장·동기화·ACP 책임을 수용하면 사실상 앱 대부분을 교체하게 된다.

## 확인된 현재 구조

### AW가 사용하는 것은 MA 앱이 아니라 공용 annotation 패키지다

AW의 `package.json`은 다음 패키지를 직접 의존한다.

- `@yoophi/markdown-annotation-core`
- `@yoophi/markdown-annotation-react`
- `@yoophi/agent-client`
- `@yoophi/workspace-auto-refresh`

MA도 앞의 annotation 패키지들을 직접 의존한다. 반면 AW에서 `apps/markdown-annotator` 또는 `@yoophi/markdown-annotator`를 import하거나 런타임 의존하는 코드는 없다. 즉 현재 구조는 다음과 같다.

```mermaid
flowchart LR
    Annotation[markdown-annotation-core/react] --> MA
    Annotation --> AW
    Client[agent-client] --> AW
    Client --> Hushline
    Client --> AskCode[ask-code]
    Client --> Mini[aw-mini]
    Acp[acp-agent-core] --> AW
    Acp --> Hushline
    Acp --> AskCode
    Chat[workbench-agent-chat] --> MA
```

따라서 “AW에서 MA 기능을 사용한다”는 말은 사용자 기능 관점에서는 맞지만, 코드 구조상으로는 **MA 앱을 재사용하는 것이 아니라 MA와 AW가 annotation 구현을 공유한다**는 의미다. 신규 앱도 같은 원칙으로 공용 패키지에 의존해야 하며, 앱 간 의존을 만들면 안 된다.

근거:

- `apps/agentic-workbench/package.json`
- `apps/markdown-annotator/package.json`
- `apps/agentic-workbench/src/features/worktree-workspace/model/use-markdown-annotation-workspace.ts`
- `apps/agentic-workbench/src/features/worktree-workspace/ui/markdown-annotation-workspace.tsx`

### MA의 현재 제품 경계

MA는 한 Markdown 문서를 열어 렌더링하고, comment/delete/highlight 등의 annotation을 작성해 agent용 prompt 문자열로 만드는 데 집중한다.

- Tauri 명령은 파일 읽기, 단일 문서 watcher 시작·정지, CLI 설치 확인·설치, 문서 창·탭 열기, 에이전트 서버 연결(`agent_connection`)이다.
- Rust domain의 핵심 port는 `MarkdownDocumentReader`다.
- annotation은 React의 `AnnotationDraft[]` 상태이며 영속 저장되지 않는다.
- `@yoophi/workbench-agent-chat`으로 문서별 ACP 에이전트 채팅을 제공하고 문서-세션 연결을 저장한다. 워크스페이스 인덱스, 지식 그래프, 변경 제안·승인 모델은 없다.
- `AnnotatorPage.tsx`가 1,000줄이 넘어 여기에 지식 그래프와 대화를 계속 추가하면 제품 도메인과 UI 조정 책임이 한 모듈로 몰릴 가능성이 높다.

근거:

- `apps/markdown-annotator/src-tauri/src/lib.rs`
- `apps/markdown-annotator/src-tauri/src/domain/document.rs`
- `apps/markdown-annotator/src-tauri/src/application/document_service.rs`
- `apps/markdown-annotator/src/pages/annotator/AnnotatorPage.tsx`

### 재사용 가능한 부분과 보강이 필요한 부분

그대로 재사용할 가치가 높은 부분:

- Markdown block 파싱과 렌더링
- 텍스트 선택 anchor 캡처
- comment/delete/highlight 표시
- annotation 목록과 문서 위치 이동
- annotation을 agent 지시문으로 표현하는 기본 formatter
- watcher와 자동 새로고침의 하위 수준 구성 요소

목표 앱에 맞게 보강할 부분:

- 순번 기반 `block-N` 대신 문서 변경에도 추적 가능한 anchor와 document revision
- React 메모리 상태 대신 annotation 영속화
- 단일 prompt 문자열 대신 구조화된 `ContextSet`
- agent 응답을 바로 파일 변경으로 취급하지 않는 `ChangeProposal → review → AppliedChange` 흐름
- 대화와 인용이 어떤 문서 revision을 사용했는지 추적하는 provenance

## 선택지 A: MA 확장

### 장점

- 기존 Tauri shell, 파일 열기, watcher, Markdown viewer와 annotation UI로 빠르게 수직 기능을 시험할 수 있다.
- 단일 문서에 feedback을 달아 agent로 보내는 흐름은 이미 있으므로 초기 데모의 화면 수가 적다.
- 기존 테스트와 fixture를 곧바로 활용할 수 있다.
- 별도 앱 등록, 아이콘, bundle identifier, root script 추가 같은 초기 설정이 줄어든다.

### 단점

- MA의 중심 개념은 `Document + Annotation`인데 목표 제품은 `KnowledgeWorkspace + Graph + Conversation + ChangeProposal`이다. 기존 module interface보다 새 책임이 훨씬 크다.
- 읽기 중심 Rust backend를 워크스페이스 탐색, 인덱싱, 영속화, ACP session, 안전한 쓰기와 충돌 처리까지 확대해야 한다. 외형은 확장이지만 구현상 대부분 새 application/domain adapter가 된다.
- 독립적인 단일 문서 검토 도구인 MA의 제품 정체성과 CLI 사용성을 유지하기 어렵다.
- 거대한 page에 기능을 추가하면 annotation UI, graph, chat, persistence가 결합되어 변경 영향 범위가 커진다.
- MA의 배포와 회귀 위험이 신규 제품 개발 주기에 묶인다.
- 이름과 bundle identity가 최종 제품을 설명하지 못해 이후 rename·migration 비용이 생긴다.

### 이 선택이 합리적인 조건

MA를 별도 제품으로 유지하지 않고 완전히 종료하며, 새 제품이 “annotation-first 단일 문서 검토” 경험을 핵심으로 계승한다는 제품 결정이 선행된 경우다. 이때도 실질적으로는 점진적 기능 추가보다 MA를 재명명하고 domain을 재구축하는 작업에 가깝다.

## 선택지 B: agentic-workspace 내 독립 앱

가칭 `apps/knowledge-workbench`를 만들고 기존 공용 모듈을 composition한다.

### 장점

- 앱의 최상위 domain을 처음부터 `KnowledgeWorkspace`로 정의할 수 있다.
- Markdown source of truth, graph index, annotation, `ContextSet`, conversation, change proposal의 경계를 명확히 나눌 수 있다.
- MA의 단일 문서 도구와 AW의 개발 workbench를 그대로 유지하면서 회귀와 릴리스 결합을 줄인다.
- 이미 공유되고 있는 annotation core/react와 ACP core/client를 앱 대 앱 복사 없이 직접 재사용할 수 있다.
- Tauri/React, FSD frontend, hexagonal Rust backend라는 모노레포 규칙에 맞춰 seam을 설계할 수 있다.
- 추후 MA나 AW에도 유효한 안정된 기능만 검증 후 공용 패키지로 추출할 수 있다.

### 단점

- 새 Tauri config, bundle identity, 아이콘, Cargo workspace member, root scripts와 배포 파이프라인이 필요하다.
- 초기에는 앱 shell과 navigation, error boundary, settings 등을 다시 조립해야 한다.
- 채팅 모델 계층은 `@yoophi/workbench-agent-chat`에 있지만 채팅 패널 UI는 앱마다 있으므로, 신규 앱에서 adapter를 만들거나 UI를 추출해야 한다.
- 너무 일찍 모든 UI를 package로 만들면 공용 패키지가 늘고 인터페이스가 성급히 고정될 수 있다.
- 일정 기간 MA, AW, 신규 앱 사이에 비슷한 composition 코드가 존재할 수 있다.

### 위험을 줄이는 원칙

- 앱 코드를 복사하지 않고 stable package와 backend crate만 재사용한다.
- 두 번째 실제 consumer가 확인되기 전에는 제품 고유 orchestration을 package로 추출하지 않는다.
- 공용 패키지는 parser/viewer/ACP protocol처럼 좁고 안정된 interface를 제공하고, workspace lifecycle은 신규 앱이 소유한다.
- MA와 AW의 기존 행동을 신규 앱 요구에 맞추려고 동시에 변경하지 않는다.

## 비교 요약

| 판단 기준 | MA 확장 | 독립 앱 |
|---|---|---|
| 초기 prototype 속도 | 빠름 | 보통 |
| 목표 domain 적합성 | 낮음 | 높음 |
| MA 기존 제품 보존 | 어려움 | 용이 |
| annotation 재사용 | 가능 | 공용 패키지로 가능 |
| ACP 결합 | 문서별 채팅 있음, workspace 단위는 추가 필요 | 기존 core/client 조합 |
| 지식 그래프·인덱스 | 기존 경계와 충돌 | 전용 domain으로 설계 |
| 장기 변경 영향 범위 | 커질 가능성 높음 | 앱 경계로 제한 가능 |
| 초기 설정·배포 비용 | 낮음 | 높음 |
| 권장 용도 | 폐기 가능한 spike | 실제 제품 개발 |

## 제안

**실제 제품은 `agentic-workspace` 안의 독립 앱으로 만든다. MA를 fork하거나 신규 앱에서 import하지 않고, 공용 annotation 패키지를 세 번째 consumer로 사용한다.**

권장 의존 방향은 다음과 같다.

```mermaid
flowchart LR
    Annotation[markdown-annotation-core/react] --> MA
    Annotation --> AW
    Annotation --> KW[Knowledge Workbench]
    Acp[acp-agent-core + agent-client] --> AW
    Acp --> Hushline
    Acp --> KW
    KW --> Domain["owns: KnowledgeWorkspace, graph index, ContextSet"]
    KW --> Lifecycle["owns: Conversation, Citation, ChangeProposal lifecycle"]
    KW --> Adapters["adapts: filesystem, watcher, SQLite/index, ACP, Tauri commands"]
```

MA는 다음 중 하나로 별도 결정한다.

1. 단일 문서 검토 도구로 유지한다.
2. 신규 앱에서 검증된 stable anchor/persistence 기능만 공용 패키지를 통해 역적용한다.
3. 신규 제품이 MA를 완전히 대체한 뒤 명시적으로 deprecate한다.

## 권장 실행 순서

1. 신규 앱 shell과 `KnowledgeWorkspace` domain을 생성한다.
2. 공용 Markdown renderer와 annotation 패키지를 연결해 한 문서에 feedback을 작성한다.
3. annotation을 구조화된 `ContextSet`으로 변환하고 `agent-client`를 통해 ACP session에 전달한다.
4. 문서 revision, 안정 anchor, annotation·conversation 영속화를 추가한다.
5. backlink/tag index와 graph projection을 추가한다.
6. agent 결과를 `ChangeProposal`로 저장하고 사용자 승인 후 파일에 반영한다.
7. 채팅 UI 또는 annotation lifecycle에 두 번째 consumer가 생겼을 때만 깊은 공용 module로 추출한다.

이 순서는 MA가 가진 검토 경험과 AW가 가진 ACP 실행 역량을 재사용하면서도, 신규 서비스의 지식 관리 domain이 기존 앱의 화면·상태 구조에 종속되는 것을 방지한다.
