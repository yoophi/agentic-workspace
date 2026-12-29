---
title: MA 기능의 통합 지식 관리 앱 관점 현재 상태
tags:
  - markdown-annotator
  - knowledge-management
  - ACP
  - architecture
  - research
---

# MA 기능의 통합 지식 관리 앱 관점 현재 상태

> 작성 기준: 2026-08-17 조사. 이후 MA에 ACP 에이전트 채팅이 추가되어(#244), main 기준으로 사실과 달라진 서술은 고쳤다. 비교 판단과 권장안은 조사 당시 것이다.

## 문서 목적

새로 만들 앱의 목표는 다음과 같다.

> 사용자가 소유하는 Markdown을 지식의 원본으로 삼아 문서와 참조를 지식 그래프로 연결하고, 사용자가 원문에 남긴 구조화된 피드백을 ACP 에이전트가 근거 있는 대화와 검토 가능한 변경안으로 처리하는 local-first 통합 지식 관리 앱을 `agentic-workspace` 모노레포 안의 독립 Tauri/React 앱으로 제공한다.

이 문서는 위 목표를 기준으로 Markdown Annotator(MA), 공유 annotation packages, Agentic Workbench(AW)의 annotation workspace가 현재 어디까지 구현되어 있는지 로컬 소스 코드로 확인한다. 또한 그대로 재사용할 부분, domain 의미를 바꿔야 할 부분, 재구현하거나 제외할 부분을 분류한다.

조사 범위는 다음과 같다.

- `apps/markdown-annotator`의 frontend와 Tauri backend
- `packages/markdown-annotation-core`
- `packages/markdown-annotation-react`
- AW에서 공유 packages를 소비하는 Markdown annotation workspace
- annotation type, anchor, lifecycle, persistence
- agent prompt formatter의 goal과 ACP 전달 경로
- 파일 감시와 reload
- 테스트, 품질 fixture, 현재 한계

## 핵심 결론

MA는 **Markdown을 읽고, 렌더링된 블록이나 선택 영역에 구조화된 피드백을 만든 뒤, 에이전트가 이해할 Markdown prompt로 변환하는 기능**까지 갖추고 있다. AW에서는 같은 저수준 packages를 사용하고 생성된 prompt를 실제 ACP 실행 흐름으로 전달한다. 따라서 신규 앱의 annotation 입력·표시·prompt 변환에 유용한 출발점이다.

그러나 현재 annotation은 장기 지식 객체가 아니라 React 메모리의 `AnnotationDraft`이다. `block-N`과 렌더 텍스트 offset은 문서 수정 후 안정적인 참조가 아니며, document revision, persistence, stale-anchor 복구, citation, agent 결과와의 연결, 승인된 변경 적용 기록이 없다. AW의 전송도 구조화된 지식 context가 아니라 하나의 문자열 prompt를 활성 agent panel로 보내는 방식이다.

따라서 다음처럼 판단한다.

- Markdown AST 파싱, selection capture, annotation overlay, prompt rendering의 순수 로직과 UI module은 재사용한다.
- `AnnotationDraft`는 영속 가능한 `Annotation` domain으로 변경하고 stable document identity, revision, resilient anchor를 추가한다.
- prompt 문자열 직접 전송은 `ContextSet` 생성과 ACP dispatch로 감싼다.
- agent의 응답을 곧바로 파일 변경으로 보지 않고 `ChangeProposal`을 생성해 사용자 승인 후 `AppliedChange`로 전이시킨다.
- MA의 단일 파일 창, CLI 설치, macOS native tab, 예제 선택 UI는 신규 앱 핵심에서 제외한다.

## 현재 module 구성

```mermaid
flowchart LR
    subgraph Core[markdown-annotation-core]
        Parser[Markdown AST parser]
        Types[Annotation / block types]
        Formatter[Agent prompt formatter]
        Quality[Quality fixtures]
    end

    subgraph ReactPkg[markdown-annotation-react]
        Selection[Selection anchors]
        Maps[Viewer annotation maps]
        Viewer[Markdown viewer]
        Dialog[Annotation dialog]
    end

    subgraph MA[Markdown Annotator]
        MAPage[AnnotatorPage state]
        MAFile[Single-file read/watch]
        Clipboard[Clipboard export]
        Chat[ACP agent chat]
    end

    subgraph AW[Agentic Workbench]
        Workspace[Worktree Markdown workspace]
        Route[Active panel routing]
        ACP[ACP session prompt]
    end

    Parser --> ReactPkg
    Types --> ReactPkg
    Formatter --> MAPage
    ReactPkg --> MAPage
    MAFile --> MAPage
    MAPage --> Clipboard
    MAPage --> Chat
    Core --> Workspace
    ReactPkg --> Workspace
    Workspace --> Route --> ACP
```

공유 seam은 이미 존재한다. `@yoophi/markdown-annotation-core`는 React나 Tauri에 의존하지 않는 파싱·타입·포맷 module이고, `@yoophi/markdown-annotation-react`는 앱별 Button, Tooltip, Dialog를 주입받아 MA와 AW의 서로 다른 UI primitive 위에서 동작한다. 두 adapter가 실제로 존재하므로 이 seam은 유지할 가치가 있다.

근거:

- `packages/markdown-annotation-core/package.json`
- `packages/markdown-annotation-core/src/index.ts`
- `packages/markdown-annotation-react/package.json`
- `packages/markdown-annotation-react/src/types.ts`
- `apps/markdown-annotator/src/shared/ui/markdown-viewer-components.tsx`
- `apps/agentic-workbench/src/features/worktree-workspace/ui/markdown-viewer-components.tsx`

## 1. Markdown 파싱과 문서 표현

### 구현된 기능

`parseMarkdownToBlocks`는 Unified/remark-parse/remark-gfm으로 Markdown을 의미 블록 배열로 바꾼다. 현재 지원하는 block type은 heading, paragraph, blockquote, list item, code, table, thematic break이다. 각 block에는 다음 정보가 있다.

- 재파싱 순서로 생성되는 `block-N` ID
- 렌더용 `content`와 원문 `rawContent`
- 순서, 시작·끝 행
- block source range
- 중첩 list의 `parentId`와 level
- heading level, code language, Mermaid metadata
- ordered/task list metadata

front matter를 화면 block에서 제외하고, 완결된 HTML comment를 제거하며, Mermaid block과 wikilink 표시도 지원한다.

근거:

- `packages/markdown-annotation-core/src/parse/parse-markdown-to-blocks.ts`
- `packages/markdown-annotation-core/src/types/markdown-block.ts`
- `packages/markdown-annotation-core/src/parse/inline-markdown.ts`
- `packages/markdown-annotation-core/src/mermaid/detect-mermaid-block.ts`

### 신규 앱 관점의 한계

- `block-N`은 stable identity가 아니다. 문서 앞부분에 block이 추가·삭제되면 뒤 block의 ID가 바뀐다.
- 반대로 순번이 같은 다른 block에 기존 annotation이 잘못 붙을 수도 있다. 현재 viewer는 ID가 존재하는지만 확인한다.
- `sourceRange`는 block 전체 범위이고 selection의 정확한 Markdown source range가 아니다.
- selection offset은 Markdown source가 아니라 **렌더 텍스트** 기준이다. bold, link, inline code 등의 문법 문자와 직접 대응하지 않는다.
- front matter 제거와 HTML comment 제거 후의 source를 파싱하므로 source offset을 원본 파일에 곧바로 적용할 수 없다.
- document ID, content hash/revision, encoding, line ending 정보가 없다.

즉 현재 block model은 preview와 일시적 피드백에는 충분하지만, 지식 그래프의 영속 참조나 안전한 patch 좌표로 사용할 수 없다.

## 2. Annotation type과 anchor

현재 type은 다섯 가지다.

| 현재 type | UI 의미 | prompt 의미 | 신규 앱 권장 의미 |
|---|---|---|---|
| `delete` | 블록/선택 영역 취소선 | 삭제 요청 | 변경 의도가 있는 피드백 |
| `change-request` | 교체 내용을 입력 | 선택 영역 교체 요청 | 변경 의도가 있는 피드백 |
| `note` | 노란 highlight/메모 | 참고 메모 | 사람/agent 모두가 참조할 지식 주석 |
| `question` | 질문 입력 | agent에게 질문 | 대화 turn의 입력 후보 |
| `approve` | 승인 메모 | 승인 정보 | 변경 승인과 분리해야 하는 리뷰 표현 |

`AnnotationDraft`는 ID, 선택적 group ID, file name, anchor, selected text, comment, type, 생성 시각으로 구성된다. 여러 block 선택은 동일 `groupId`를 가진 여러 draft로 표현한다.

`AnnotationAnchor`는 block ID, 렌더 텍스트 start/end offset, selected text, line range, block source start/end를 보유한다. 브라우저 `Range`에서 block별 anchor를 만들며, 여러 block에 걸친 선택도 처리한다.

근거:

- `packages/markdown-annotation-core/src/types/annotation.ts`
- `packages/markdown-annotation-react/src/use-selection-anchors.ts`
- `apps/markdown-annotator/src/pages/annotator/AnnotatorPage.tsx`
- `apps/agentic-workbench/src/features/worktree-workspace/model/use-markdown-annotation-workspace.ts`

### 표시 정책

- 전체 block `delete`는 block 전체에 취소선을 표시한다.
- 부분 `delete`는 inline 취소선으로 표시한다.
- 부분 `note`는 노란 highlight와 tooltip으로 표시한다.
- block `note`는 block 우측의 note 아이콘/tooltip에 모은다.
- `change-request`, `question`, `approve`는 현재 inline mark map에 들어가지 않는다. annotation 목록과 block의 annotated 상태에는 남지만 선택 구간 자체의 시각 표현은 없다.
- 겹치는 inline annotation은 먼저 시작한 것만 쓰고 뒤 항목은 건너뛴다.

inline annotation이 있어도 `MarkdownViewer`는 `ReactMarkdown` 경로로 렌더하고, `rehypeInlineAnnotations`가 렌더 결과의 text node에 `<mark>`를 넣어 Markdown 서식을 보존한다. code block은 plain text segment로 표시한다.

근거:

- `packages/markdown-annotation-react/src/build-viewer-annotation-maps.ts`
- `packages/markdown-annotation-react/src/segment-text.ts`
- `packages/markdown-annotation-react/src/MarkdownViewer.tsx`
- `packages/markdown-annotation-react/src/rehype-inline-annotations.ts`

## 3. Annotation lifecycle과 persistence

### MA

MA의 모든 annotation 상태는 `AnnotatorPage`의 `useState<AnnotationDraft[]>`에 있다.

```mermaid
stateDiagram-v2
    [*] --> Draft: block 또는 selection 선택
    Draft --> Active: 저장
    Active --> Active: type/comment 편집
    Active --> [*]: 삭제
    Active --> [*]: 다른 문서 열기
    Active --> [*]: 에이전트 채팅으로 전송
    Active --> [*]: 앱 종료
```

- block comment/delete와 부분 선택 note/delete를 생성할 수 있다.
- dialog에는 다섯 type 모두 표시된다.
- 여러 block 선택은 group으로 생성·편집·삭제된다.
- 다른 문서나 예제를 열 때 annotation 배열을 초기화한다.
- 같은 문서의 외부 변경을 reload할 때는 배열을 유지한다.
- 파일, sidecar, Markdown, SQLite 어디에도 저장하지 않는다.

근거: `apps/markdown-annotator/src/pages/annotator/AnnotatorPage.tsx`

### AW

AW의 공유 hook은 `Record<documentPath, AnnotationDraft[]>`로 파일별 상태를 유지한다. 같은 mounted workspace에서 파일을 오갈 때는 annotation이 남지만, component가 unmount되거나 앱을 재시작하면 사라진다.

현재 상위 orchestration은 완전히 단일화되지 않았다.

- Speckit preview는 `useMarkdownAnnotationWorkspace` hook과 `MarkdownAnnotationWorkspace` UI를 사용한다.
- 일반 Markdown workspace에는 유사한 annotations-by-file, draft, selection, prompt 로직이 `worktree-workspace-panel.tsx` 안에 다시 구현되어 있다.

이는 core/react packages가 저수준 module로서는 재사용되지만 annotation aggregate의 lifecycle을 책임지는 deep module은 아직 없다는 뜻이다.

근거:

- `apps/agentic-workbench/src/features/worktree-workspace/model/use-markdown-annotation-workspace.ts`
- `apps/agentic-workbench/src/features/worktree-workspace/ui/markdown-annotation-workspace.tsx`
- `apps/agentic-workbench/src/features/worktree-workspace/ui/worktree-workspace-panel.tsx`

### 영속 기능으로 전환할 때 필요한 것

- stable `annotationId`, `documentId`, `workspaceId`
- anchor를 만든 `baseRevision`
- source quote와 앞뒤 문맥을 포함한 resilient anchor
- status: active, resolved, orphaned, superseded
- author가 user인지 agent인지 구분
- 생성/수정/해결 시간
- 대화, ContextSet, ChangeProposal과의 연결
- 문서 rename/move와 외부 수정 후 re-anchor 정책
- 저장 adapter와 migration

## 4. Prompt formatter와 goal

`formatAnnotationsForAgent`는 file path, goal, 추가 instruction, annotation group을 하나의 Markdown prompt로 만든다.

현재 goal은 다음 세 가지다.

- `edit-document`: 실행 가능한 annotation을 문서 수정 요청으로 해석
- `review-reference`: 검토 참고용이며 명시 요청 없이는 수정하지 않음
- `custom`: 사용자 추가 지침 우선

formatter는 annotation을 문서 순서대로 정렬하고 group을 하나의 피드백으로 묶는다. line range, 선택 text, offset, 짧은 원문 문맥을 출력한다. `change-request`에는 block의 raw Markdown을 추가하고, 전체 block `delete`에도 raw Markdown을 쓴다. 다섯 annotation type을 모두 문자열로 포맷할 수 있다.

근거:

- `packages/markdown-annotation-core/src/format/format-annotations-for-agent.ts`
- `packages/markdown-annotation-core/src/format/format-annotations-for-agent.test.ts`

### 앱별 사용 차이

- MA는 `Copy prompt`로 기본 goal의 결과를 clipboard에 복사하거나, 채팅 입력에 annotation을 첨부해 ACP 에이전트에게 보낸다. 채팅에 입력한 글이 있으면 `custom` goal의 instruction, 없으면 `edit-document`가 된다.
- AW의 annotation workspace는 별도 goal picker 없이 formatter 기본값인 `edit-document`를 사용한다.
- AW는 생성된 문자열을 현재 worktree session의 외부 prompt request로 전달한다.

### 신규 앱 관점의 한계

- 결과가 구조화된 `ContextSet`이 아니라 사람이 읽는 단일 문자열이다.
- annotation ID, document ID, revision, machine-readable source reference가 prompt에서 유실된다.
- token budget, context 선택 이유, retrieval 결과, 신뢰도, prompt version이 없다.
- `question`과 `approve` formatting 구현은 있으나 현재 formatter 단위 테스트는 `change-request`, `note`, `delete` 중심이다.
- `edit-document` footer는 `delete`와 `change-request` 실행, `note` 참고만 명시하며 question/approve의 완료 조건은 분명하지 않다.
- `approve` annotation은 리뷰 표현일 뿐 실제 `ChangeProposal` 승인 상태로 사용하면 안 된다.

formatter 자체는 presentation adapter로 재사용할 수 있지만, 신규 앱 domain의 정본이 되어서는 안 된다.

## 5. AW에서 ACP로 전달되는 실제 경로

```mermaid
sequenceDiagram
    participant U as User
    participant W as MarkdownAnnotationWorkspace
    participant P as ProjectWorktreeSessionPage
    participant A as AgentRunPanel
    participant T as Tauri command
    participant C as workbench-core / acp-agent-core
    participant R as ACP provider

    U->>W: Send annotation prompt
    W->>P: onSendAnnotationPrompt(prompt string)
    P->>A: externalPromptRequest(id, text)
    alt 실행 중인 run 있음
        A->>A: queue prompt
    else agent/session 설정 완료
        A->>A: start run with prompt
    else 설정 부족
        A->>A: composer draft에 보관
    end
    A->>T: start_agent_run 또는 send_prompt_to_run
    T->>C: run.start 또는 run.sendPrompt
    C->>R: ACP session/prompt TextContent
```

annotation Send 버튼의 기본 delivery는 명시되지 않아 AW의 일반 external request 정책을 따른다. 활성 run이 있으면 queue에 넣고, 실행 가능한 설정이면 새 run을 시작하며, agent/session 선택이 부족하면 composer에 prompt를 둔다. 이후 Tauri `send_prompt_to_run`이 Workbench의 `run.sendPrompt` 연산을 호출하고, `workbench-core`의 ACP run engine을 거쳐 ACP `session/prompt`의 text content로 전달된다.

근거:

- `apps/agentic-workbench/src/features/worktree-workspace/ui/markdown-annotation-workspace.tsx`
- `apps/agentic-workbench/src/pages/project-worktree-session/ui/project-worktree-session-page.tsx`
- `apps/agentic-workbench/src/features/agent-run/ui/worktree-agent-run-area.tsx`
- `apps/agentic-workbench/src/features/agent-run/ui/agent-run-panel.tsx`
- `apps/agentic-workbench/src/entities/agent-run/api/agent-run-repository.ts`
- `apps/agentic-workbench/src-tauri/src/inbound/tauri_commands.rs`
- `crates/workbench-core/src/infrastructure/run/acp_run_engine.rs`
- `crates/acp-agent-core/src/infrastructure/acp/runner.rs`

현재 경로는 실제 ACP 실행을 재사용할 수 있다는 점이 강점이다. 반면 annotation, agent run, provider session, 응답, 실제 파일 변경 사이의 domain linkage가 없다. prompt 전송 후 agent가 raw filesystem을 사용해 파일을 직접 바꿀 수 있으며, annotation에서 시작된 변경인지 추적하거나 사용자 diff 승인을 강제하지 않는다.

## 6. 파일 읽기, watcher, reload

### MA backend

MA의 Rust backend는 hexagonal 형태의 최소 read path를 갖는다.

- `MarkdownDocumentReader` port
- `FsDocumentReader` adapter
- `DocumentService`
- Tauri inbound command

실제 파일 기능은 UTF-8 text read뿐이다. write, atomic save, revision, hash, conflict detection은 없다.

watcher는 현재 문서의 부모 폴더를 non-recursive로 감시하고 대상 file name과 관련된 이벤트를 300ms debounce한 뒤 해당 window에 event를 보낸다. 창마다 watcher handle을 하나 보관한다. frontend는 watcher event와 30초 polling fallback으로 파일을 다시 읽으며, text가 바뀔 때만 document state를 교체한다. 읽기 실패 시 stale 상태를 표시한다.

근거:

- `apps/markdown-annotator/src-tauri/src/domain/document.rs`
- `apps/markdown-annotator/src-tauri/src/application/document_service.rs`
- `apps/markdown-annotator/src-tauri/src/infrastructure/fs_document_reader.rs`
- `apps/markdown-annotator/src-tauri/src/infrastructure/fs_document_watcher.rs`
- `apps/markdown-annotator/src-tauri/src/inbound/tauri_commands.rs`
- `apps/markdown-annotator/src/entities/document/api/documentApi.ts`
- `apps/markdown-annotator/src/pages/annotator/AnnotatorPage.tsx`
- `packages/workspace-auto-refresh/src/refresh-options.ts`

### AW

AW는 worktree 전체 watcher event로 TanStack Query cache를 선별 invalidate하고, Markdown file list와 선택 file content를 갱신한다. 이 방식은 신규 KnowledgeWorkspace의 folder watcher에 더 가까운 출발점이다.

근거: `apps/agentic-workbench/src/features/worktree-workspace/ui/worktree-workspace-panel.tsx`

### 신규 앱에서 보완할 사항

- workspace recursive watch와 rename/move pairing
- 파일별 content revision/hash
- user save, agent apply, 외부 editor write의 origin 구분
- stale annotation 탐지 및 re-anchor
- index update와 file apply를 하나의 application workflow로 조정
- atomic write, conflict preservation, recovery

MA 단일-file watcher를 그대로 확대하기보다는 AW worktree watcher 개념과 Hubble 조사에서 얻은 충돌 처리 원칙을 KnowledgeWorkspace adapter로 통합해야 한다.

## 7. 테스트와 품질 상태

### 확인된 자동화 범위

`markdown-annotation-core`에는 parser, inline Markdown, TOC, Mermaid 탐지, prompt formatter, quality fixture 테스트가 있다. quality fixtures는 CommonMark list 20개, annotation 10개, recovery/safety 10개로 구성된다.

`markdown-annotation-react`에는 viewer, block-to-view maps, text segmentation, TOC, Mermaid, scroll, list order 테스트가 있다. viewer는 2,000개 block을 2초 안에 server render하는 성능 조건과 unsafe HTML/JavaScript link 방지를 검사한다.

MA에는 reload 판단, stale file, Mermaid reload와 shared refresh interval 테스트가 있다. Rust watcher에는 정확한 path, atomic-save 형태의 file-name event, 무관한 file 필터 테스트가 있다.

AW에는 파일별 annotation 선택 helper와 workspace wiring을 확인하는 테스트가 있다.

근거:

- `packages/markdown-annotation-core/src/quality/fixtures.ts`
- `packages/markdown-annotation-core/src/quality/assert-rendering-fixture.test.ts`
- `packages/markdown-annotation-core/src/format/format-annotations-for-agent.test.ts`
- `packages/markdown-annotation-react/src/MarkdownViewer.test.tsx`
- `packages/markdown-annotation-react/src/segment-text.test.ts`
- `packages/markdown-annotation-react/src/build-viewer-annotation-maps.test.ts`
- `apps/markdown-annotator/src/pages/annotator/annotator-auto-reload.test.tsx`
- `apps/markdown-annotator/src-tauri/src/infrastructure/fs_document_watcher.rs`
- `apps/agentic-workbench/src/features/worktree-workspace/model/use-markdown-annotation-workspace.test.ts`

### 이번 조사에서 실행한 검증

2026-08-17 기준 다음 테스트를 실행했다.

| 대상 | 결과 |
|---|---:|
| `@yoophi/markdown-annotation-core` | 8 files, 87 tests 통과 |
| `@yoophi/markdown-annotation-react` | 9 files, 98 tests 통과 |
| `@yoophi/markdown-annotator` 전체 frontend 테스트 | 5 files, 17 tests 통과 |
| AW annotation hook/UI 대상 테스트 | 2 files, 2 tests 통과 |

### 부족한 검증

- 실제 DOM selection의 multi-block/browser별 동작 테스트가 거의 없다. `getSelectionAnchors` 단위 테스트는 selection이 없는 경우만 확인한다.
- annotation을 둔 상태에서 문서 앞/중간이 바뀌었을 때 정확히 re-anchor하거나 orphan 처리하는 테스트가 없다.
- Markdown inline syntax 위에 annotation이 놓일 때 서식과 offset이 보존되는 end-to-end fixture가 부족하다.
- overlapping annotation은 skip 정책만 있고 사용자가 충돌을 이해하는 UI 검증이 없다.
- question/approve prompt 계약 테스트가 없다.
- annotation persistence/migration/restart 복구 테스트가 없다.
- annotation prompt가 ACP로 전달되고 응답·파일 변경까지 연결되는 end-to-end 테스트가 없다.
- prompt injection과 note content의 untrusted context 처리 테스트가 없다.

## 8. 신규 앱 목표 기준 기능 분류

### 그대로 재사용

| 기능/module | 판단 이유 |
|---|---|
| CommonMark/GFM block parser의 기본 구조 | preview, TOC, selection shell의 검증된 기반이다. |
| Markdown block/viewer type의 렌더 전용 부분 | knowledge document preview에서 즉시 사용할 수 있다. |
| TOC 추출과 scroll | 문서 탐색 기능으로 독립적이다. |
| Mermaid 탐지·fallback·expanded view | 지식 문서 표현 기능으로 유용하다. |
| browser selection을 block별로 분해하는 UX | multi-block feedback 입력의 기반이다. |
| annotation dialog의 UI primitive injection seam | 신규 앱 UI kit adapter를 추가할 수 있다. |
| viewer annotation maps의 기본 표시 정책 | delete/note의 preview 표현에 재사용할 수 있다. |
| prompt formatter의 사람이 읽는 Markdown renderer | ContextSet의 ACP text adapter로 활용할 수 있다. |
| `acp-agent-core`의 prompt dispatch | 신규 앱의 ACP 실행 기반으로 그대로 사용할 수 있다. |

### 변경 필요

| 현재 기능 | 필요한 변경 |
|---|---|
| `AnnotationDraft` | 영속 `Annotation` aggregate로 승격하고 workspace/document/revision/author/status를 추가한다. |
| `block-N` anchor | stable block ID가 있으면 사용하고, 없으면 source quote + prefix/suffix + source range + revision의 복합 anchor를 사용한다. |
| 렌더 text offset | 표시용 offset과 Markdown source용 anchor를 분리한다. |
| annotation type | 사용자 의도를 보존하되 `approve` 표현과 proposal 승인 command를 분리한다. |
| viewer maps | 다섯 type의 시각 의미, overlap, orphan 상태를 표현한다. |
| inline renderer | annotation 존재 시에도 Markdown inline syntax를 보존해야 한다. |
| prompt formatter | `ContextSet`을 입력받는 adapter로 변경하고 stable reference/revision/citation을 포함한다. |
| AW annotations-by-file state | application module과 persistence port 뒤로 이동한다. |
| prompt Send | target, delivery, permission, ContextSet을 명시하는 `AskAgent` use case로 감싼다. |
| watcher/reload | workspace-wide revision tracking과 re-anchor workflow를 추가한다. |
| file path identity | stable document ID와 현재 path를 분리한다. |

### 재구현

| 기능 | 이유 |
|---|---|
| annotation persistence/repository | 현재 구현이 없다. Markdown sidecar 또는 app DB 정책부터 결정해야 한다. |
| resilient re-anchoring | 현재 ID/offset으로는 외부 수정 후 신뢰할 수 없다. |
| `ContextSet` builder | 현재 prompt 문자열은 context provenance와 token budget을 표현하지 못한다. |
| citation navigation | agent 응답에서 stable knowledge reference로 돌아가는 기능이 없다. |
| `ChangeProposal` 생성·검증·diff | agent의 파일 변경을 검토 가능한 domain object로 만드는 계층이 없다. |
| `AppliedChange` 승인·적용·감사 기록 | 승인 command, revision guard, atomic apply, 결과 기록이 없다. |
| annotation/agent lifecycle 연결 | annotation이 어느 conversation/run/proposal에서 처리됐는지 추적하지 않는다. |
| KnowledgeWorkspace watcher/index coordination | MA single-file와 AW worktree refresh는 지식 index transaction을 모른다. |

### 제외 또는 후순위

| 기능 | 판단 |
|---|---|
| MA 예제 문서 picker | 제품 개발/데모 용도이며 실제 workspace UX와 다르다. |
| clipboard export | 보조 기능으로 남길 수 있지만 ACP 통합의 주 흐름은 아니다. |
| 문서마다 별도 native window/tab | workspace 중심 앱의 첫 출시에는 불필요하다. |
| `ma` CLI installer/launcher | 신규 앱의 핵심 가치가 아니며 후순위다. |
| MA의 인접 file-name 기반 wikilink open | 지식 graph resolver로 대체한다. |
| Git worktree 전용 path/model | KnowledgeWorkspace adapter로 교체한다. |
| Flashcard와 canvas | 제품 범위에서 제외한다. |

## 9. 권장 신규 domain 관계

```mermaid
classDiagram
    class Annotation {
      +AnnotationId id
      +DocumentId documentId
      +DocumentRevision baseRevision
      +AnnotationIntent intent
      +ResilientAnchor anchor
      +AnnotationStatus status
      +resolve()
      +reanchor()
    }

    class ContextSet {
      +ContextSetId id
      +ConversationId conversationId
      +KnowledgeReference[] references
      +AnnotationId[] annotationIds
      +PromptPolicy policy
      +renderForAgent()
    }

    class ChangeProposal {
      +ProposalId id
      +ContextSetId contextSetId
      +AgentRunId agentRunId
      +ProposedPatch[] patches
      +ProposalStatus status
      +validateAgainstCurrentRevision()
    }

    class AppliedChange {
      +AppliedChangeId id
      +ProposalId proposalId
      +ApprovalDecision decision
      +DocumentRevision before
      +DocumentRevision after
      +AppliedPatch[] patches
    }

    Annotation "1..*" --> "0..*" ContextSet : selected into
    ContextSet "1" --> "0..*" ChangeProposal : grounds
    ChangeProposal "1" --> "0..1" AppliedChange : approved as
    AppliedChange "0..*" --> "0..*" Annotation : resolves/supersedes
```

### `Annotation`

사람이 원문에 남긴 피드백 자체다. agent prompt의 문자열 조각이 아니며 파일 patch도 아니다. 원문이 바뀌면 active, orphaned, re-anchored, resolved 상태를 명시적으로 가진다.

권장 interface 예시:

```text
createAnnotation(documentId, revision, intent, selection, comment) -> Annotation
listAnnotations(documentId, status?) -> Annotation[]
reanchorAnnotations(documentId, newRevision) -> ReanchorReport
resolveAnnotations(annotationIds, resolution) -> AnnotationResolution
```

### `ContextSet`

한 agent turn에 어떤 지식을 왜 제공했는지 나타내는 immutable snapshot이다. annotation, 현재 문서/선택, pinned 문서, backlinks, 검색 결과를 stable `KnowledgeReference`로 보유한다. prompt text는 이 객체의 ACP adapter가 만드는 표현이다.

### `ChangeProposal`

agent가 제안했지만 아직 적용되지 않은 변경이다. base revision과 patch별 근거 citation을 갖는다. annotation의 `approve` type은 이 상태를 바꾸지 못하며, 별도의 사용자 approval command만이 상태를 바꾼다.

### `AppliedChange`

사용자 결정과 revision 검사를 통과해 실제 Markdown에 반영된 결과다. proposal, 승인자/시각, before/after revision, 적용된 patch, 해결된 annotation을 기록한다. index refresh와 watcher suppression도 이 application workflow 안에서 조정한다.

## 10. 권장 deep module과 seam

현재 core/react packages는 깊이가 적절하지만 상위 lifecycle이 얕고 중복되어 있다. 신규 앱에서는 다음 module이 복잡성을 흡수해야 한다.

### `AnnotationWorkspace`

작은 interface 뒤에 creation, validation, persistence, grouping, re-anchor, orphan 처리를 숨긴다.

```text
annotate(command) -> AnnotationChangeSet
query(query) -> AnnotationView
reconcile(documentChange) -> ReanchorReport
```

### `AgentContextBuilder`

UI가 formatter option과 search 결과를 직접 조립하지 않게 한다.

```text
build(request) -> ContextSet
```

내부에서 selection, annotation, backlinks, retrieval, token budget, trust marker를 처리한다.

### `KnowledgeChangeWorkflow`

ACP agent가 파일을 직접 쓰는 대신 다음 interface를 지난다.

```text
propose(agentResult, contextSetId) -> ChangeProposal
review(proposalId, decision) -> ReviewResult
apply(proposalId) -> AppliedChange
```

UI와 Knowledge MCP가 이 같은 application module을 호출해야 규칙과 검증이 한곳에 모인다.

## 11. 구현 우선순위

1. 공유 packages를 신규 app preview에 연결하되 현재 behavior fixture를 그대로 통과시킨다.
2. `AnnotationDraft`와 React state 바깥에 `AnnotationWorkspace` domain/application module 및 persistence port를 만든다.
3. stable document identity와 revision을 도입하고 resilient anchor/re-anchor fixture를 먼저 만든다.
4. 현재 formatter를 `ContextSet -> ACP text` adapter로 감싸고 annotation ID와 citation reference를 보존한다.
5. AW의 external prompt routing과 `acp-agent-core`를 사용해 annotation 기반 `AskAgent` vertical slice를 완성한다.
6. agent 쓰기를 `ChangeProposal -> review -> AppliedChange`로 제한한다.
7. external editor 변경, agent apply, rename, app restart를 포함한 end-to-end 복구 테스트를 추가한다.

첫 vertical slice의 완료 기준은 다음과 같다.

> 사용자가 Markdown의 한 구절에 note 또는 change request를 남기고 앱을 재시작해도 annotation이 유지되며, 이를 포함한 ContextSet을 ACP 에이전트에게 보내고, agent가 근거 citation이 달린 ChangeProposal을 반환하며, 사용자가 diff를 승인할 때만 revision 검사를 거쳐 Markdown과 지식 index가 함께 갱신된다.

## 최종 평가

MA 기능은 신규 앱에서 버릴 prototype이 아니라 **annotation interaction과 agent-readable feedback 표현의 검증된 기반**이다. 특히 core/react 분리는 이미 MA와 AW 두 consumer가 사용하는 실재 seam이라 높은 재사용 가치가 있다.

다만 현재 구현의 중심 개념인 `AnnotationDraft -> prompt string`을 신규 제품의 domain으로 그대로 확대하면 안 된다. 신규 앱의 목표에서는 `Annotation -> ContextSet -> ChangeProposal -> AppliedChange`가 핵심 lifecycle이며, 현재 packages는 이 lifecycle 안의 parser, viewer, selection adapter, prompt renderer 역할로 배치하는 것이 적절하다.
