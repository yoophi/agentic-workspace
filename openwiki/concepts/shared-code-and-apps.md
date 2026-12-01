---
type: shared-application-concepts
title: 공유 코드와 보조 앱
description: Git, Markdown annotation, ACP, Workbench 클라이언트 공유 계층의 실제 소비자와 승격 경계를 설명한다. 앱별 Tauri 어댑터와 공유 계약을 안전하게 변경하는 데 필요한 검증 범위를 정리한다.
tags: [shared-code, desktop-apps, git, markdown, acp, workbench]
verified:
  - by: openwiki/0.9.0
    at: 2026-12-01T15:21:58.637Z
sources:
  - id: openwiki-source-08b1d49fa5b171c516553c9c
    resource: repo://apps/agentic-workbench/src/app/bootstrap-transport.ts
  - id: openwiki-source-bde5ac61bb90518aa0919d40
    resource: repo://apps/git-explorer/package.json
  - id: openwiki-source-c5c16c2a3cf123453fee816e
    resource: repo://apps/git-explorer/src/entities/repository/api.ts
  - id: openwiki-source-946cf4b81e810e07e6764258
    resource: repo://apps/hushline/src/shared/api/agent.ts
  - id: openwiki-source-93db040f6923e77795763a79
    resource: repo://apps/hushline/src/shared/lib/use-run-event-stream.ts
  - id: openwiki-source-f55b8f49293cfe2f5f54e84a
    resource: repo://apps/markdown-annotator/src/shared/ui/markdown-viewer-components.tsx
  - id: openwiki-source-76aeb0225ffefd2ae23faabb
    resource: repo://crates/acp-agent-core/src/application/send_prompt.rs
  - id: openwiki-source-6451524e3c487bcd3be58eef
    resource: repo://crates/acp-agent-core/src/application/start_agent_run.rs
  - id: openwiki-source-b92956c59034c9c0aff6a7ef
    resource: repo://crates/acp-agent-core/src/domain/run.rs
  - id: openwiki-source-9b1020ef0609a3ff5a07676f
    resource: repo://crates/git-core/src/git_cli.rs
  - id: openwiki-source-569413378628e22622d83373
    resource: repo://crates/git-core/src/ports.rs
  - id: openwiki-source-f2c84416b8952a9068ee058a
    resource: repo://packages/agent-client/src/contract.test.ts
  - id: openwiki-source-f0dc0c3a07a4f577558cd1af
    resource: repo://packages/agent-client/src/repository.ts
  - id: openwiki-source-fe840320e7cdefc09bb60d3e
    resource: repo://packages/agent-client/src/types.ts
  - id: openwiki-source-a00cbe65c3d3de844e4a7644
    resource: repo://packages/git-graph/src/graph-layout.ts
  - id: openwiki-source-27879cefb65dc057efa09a79
    resource: repo://packages/markdown-annotation-core/src/parse/parse-markdown-to-blocks.ts
  - id: openwiki-source-00fcfe4540d8ffbcb0b432b5
    resource: repo://packages/markdown-annotation-core/src/quick-prompt/build-quick-prompt-context.ts
  - id: openwiki-source-54fe062640fc5b5012925c0d
    resource: repo://packages/markdown-annotation-react/src/MarkdownViewer.tsx
  - id: openwiki-source-cdac7746c8203ca404d1859d
    resource: repo://packages/markdown-annotation-react/src/MermaidDiagram.tsx
  - id: openwiki-source-27167fd2ea48bbd45acb6347
    resource: repo://packages/workbench-agent-client/package.json
  - id: openwiki-source-611e1bac344822828e210b58
    resource: repo://packages/workbench-agent-client/src/client.ts
  - id: openwiki-source-8086155ce9b57b82c1abfb13
    resource: repo://packages/workbench-client/src/connection.test.ts
  - id: openwiki-source-44e278e1934e35cff8cb49bd
    resource: repo://packages/workbench-client/src/connection.ts
  - id: openwiki-source-39d440a994d3b9e306a39245
    resource: repo://packages/workbench-client/src/event-client.ts
  - id: openwiki-source-aee9de2129631fb6aefec280
    resource: repo://packages/workbench-client/src/index.ts
generated: { by: "openwiki/0.9.0", at: "2026-12-01T15:21:58.637Z" }
---

# 공유 코드와 보조 앱

공유 패키지는 앱의 편의를 위한 재수출 장소가 아니라, **여러 소비자가 동일하게 해석해야 하는 도메인 규칙·데이터 형태·복구 의미**의 승격 지점이다. 반대로 repository ID를 경로로 해석하는 일, Tauri command 이름, 앱의 디자인 시스템 결합, 로컬 저장과 창 수명은 앱 어댑터에 남는다. 더 넓은 프로세스/전달 경계는 [시스템 경계](../architecture/system-boundaries.md), ACP/MCP 자체는 [ACP와 MCP](../integrations/acp-and-mcp.md)를 함께 참조한다.

```mermaid
flowchart TD
  GE["Git Explorer"] --> GG["git-graph"]
  GE --> GUI["git-ui"]
  GUI --> GG
  MA["Markdown Annotator"] --> MAC["markdown-annotation-core"]
  MA --> MAR["markdown-annotation-react"]
  MAR --> MAC
  HL["Hushline"] --> AC["agent-client"]
  AW["Agentic Workbench"] --> WC["workbench-client"]
  AW --> AC
  WC --> Server["Workbench server"]
  AC --> Tauri["Tauri ACP commands and events"]
```

*이 그림은 현재 manifest와 import에 나타나는 주요 공유 소비자 및 두 별도 전송 경계를 보여 준다.*

## 승격 기준과 앱의 책임

다음 조건을 모두 만족할 때 공유 계층으로 올린다.

- 적어도 두 소비자가 같은 타입/알고리즘/복구 규칙을 필요로 하고, 한쪽의 UI나 영속 모델을 끌어들이지 않는다.
- 입력과 출력, 실패 의미를 테스트할 수 있다. 예를 들어 Git 그래프 lane 계산은 DOM과 무관한 순수 함수이고, Markdown 파서는 Markdown AST를 블록·범위 메타데이터로 바꾼다.
- 플랫폼 결합은 경계에 둔다. `git-core`는 `working_directory` 기반 포트와 git CLI 구현을 제공할 뿐 앱별 `repositoryId`를 알지 못하며, Git Explorer가 `repositoryId`를 Tauri 요청으로 보낸다.

따라서 앱은 공유 계약을 자신의 런타임에 맞추는 **얇은 어댑터**를 소유한다. Markdown Annotator는 `MarkdownViewerComponents`에 자기 Base UI dialog/tooltip/button을 주입하고, Hushline은 공유 ACP 호출을 재노출하면서 문서·대화 저장 command만 추가한다. 공유 React 컴포넌트가 특정 앱의 UI primitive나 Tauri command를 직접 import하면 이 경계가 무너진다.

## Git: Rust 읽기 포트, TypeScript 모델, 앱 화면

`crates/git-core`는 history, commit graph, detail, file diff와 working-tree status/diff를 `repository_path`로 읽는 `GitHistoryReader`/`GitWorktreeStatusReader` 포트 및 `GitCliHistoryReader` 구현으로 묶는다. 후속 페이지에서 cursor가 더 이상 존재하지 않으면 `cursor_invalidated` 페이지를 돌려 rebase 등의 이력 재작성을 소비자에게 알린다. 첫 페이지의 graph 조회는 count/head/log/refs를 병렬로 읽고, 후속 페이지는 불필요한 전수 계산을 피한다.

프런트엔드에서 `@yoophi/git-graph`는 Git DTO와 commit DAG를 lane/connection row로 계산하는 DOM-독립 로직을, `@yoophi/git-ui`는 페이지 결합·가상 행·diff 파싱과 React 표시 컴포넌트를 제공한다. Git Explorer는 Tauri `invoke`로 repository/worktree command를 호출하고, React Query key와 선택·필터·패널 상태를 소유하며, 이 두 패키지를 조합한다. Agentic Workbench도 두 Git 패키지를 manifest에서 소비하므로, Git Explorer 전용 파일에 알고리즘을 다시 넣지 않는다.

**안전한 변경.** Rust 응답 DTO, `git-graph` 타입, graph layout, `git-ui` props는 함께 호환돼야 한다. pagination/cursor 의미나 Git CLI 출력 파싱을 바꾸면 `git-core`의 cursor-invalidated·첫/후속 페이지 분기를 먼저 검증하고, graph lane 결과와 Git Explorer의 Tauri adapter/무한 조회를 확인한다. 단순 화면 배치 변경은 `git-ui` 또는 Explorer에서 끝낼 수 있지만 앱 고유 repository 관리 모델을 `git-core`로 올리면 안 된다.

## Markdown annotation: 의미 모델과 렌더링 주입의 분리

`@yoophi/markdown-annotation-core`는 frontmatter와 HTML comment를 처리한 CommonMark/GFM AST에서 heading, paragraph, list item, code 등 의미 블록을 만든다. 각 블록에는 안정적으로 그 렌더링에서만 쓰이는 `block-*` ID, 원문 범위/행, list parent 관계, Mermaid 탐지 결과가 들어간다. annotation 포맷, TOC, wikilink 변환, Mermaid 탐지, 그리고 selection/block/document quick prompt의 컨텍스트 생성도 이 계층의 책임이다. quick prompt는 빈 컨텍스트를 거부하고 기본 24,000자 한도를 넘긴 본문을 자르며, 축소 사실과 원래 길이를 결과에 명시한다.

`@yoophi/markdown-annotation-react`는 그 모델을 화면에 표시하고 주석 세그먼트, TOC, scroll, Mermaid 확대, 다이얼로그용 타입 계약을 제공한다. 소비 앱이 `components` prop으로 Button, Tooltip, Mermaid dialog를 공급하므로 패키지가 한 디자인 시스템에 종속되지 않는다. Mermaid는 동적 import 후 `securityLevel: "strict"`로 렌더하며, 빈 소스·구문/파싱 오류·런타임 오류를 구분하고 원문과 실패 이유를 보여 준다.

Markdown Annotator는 core에서 문서 블록과 quick-prompt context를 만들고 React 패키지에 앱 UI 어댑터를 전달한다. 전송 대상의 availability와 비어 있지 않은 prompt/context는 앱 다이얼로그에서 별도로 확인한다. 즉 공유 계층은 **무엇을 첨부할지와 어떻게 표시할지**를 정의하고, 문서를 읽고 감시하거나 실제 agent에게 보내는 일은 앱의 Tauri/feature 계층에 남는다.

**안전한 변경.** 파서·범위·frontmatter 처리 변경은 `parse-markdown-to-blocks` 및 TOC/quick-prompt/quality fixture 테스트를 함께 실행하고, selection anchor와 앱 자동 새로고침 테스트를 확인한다. viewer 변경은 `MarkdownViewer`, list 순서, annotation-map, Mermaid 실패/확대 테스트와 Annotator의 주입 어댑터를 확인한다. `block-*`는 영속 식별자가 아니므로 문서 간 또는 재파싱 간 안정 ID라고 가정해 저장 키로 승격하지 않는다.

## ACP agent run: 구형 Tauri 전용 계약

`@yoophi/agent-client`와 `acp-agent-core`는 **서버-client seam이 아니라 Tauri ACP run 계약**이다. TypeScript 패키지는 `start_agent_run`, prompt/steer/cancel/permission command를 `@tauri-apps/api/core`의 `invoke`로 호출하고, `agent-run-event`와 fallback window event를 구독한다. 반환한 dispose 함수는 listener를 제거하고, 늦게 도착한 비동기 unlisten도 처리한다. 타입은 camelCase `AgentRunRequest`와 `RunEventEnvelope`를 선언하며 Rust domain의 serde 명명 규칙과 맞춘다.

Rust의 `StartAgentRunUseCase`는 run을 registry에 먼저 reserve하고 task handle을 붙인 뒤 launcher를 실행한다. launch 실패는 error event와 `finish_run`으로 정리하며, session attach가 실패하면 commander를 abort한다. 시작 gate가 닫힌 경우에는 launcher를 부르지 않고 run을 끝낸다. prompt 전송은 공백 prompt 또는 활성 run 부재를 즉시 거부하고, 비동기 dispatch 실패는 run error event로 알린다.

현재 직접 소비자는 Hushline과 Agentic Workbench다. Hushline의 `useRunEventStream`은 한 번에 하나의 구독만 유지하고 `runId`가 정해진 뒤 다른 run의 envelope를 무시한다. Ask Code의 manifest에는 이 패키지가 있지만 현재 source import는 확인되지 않는다. 따라서 이 패키지의 command/event 이름이나 wire type 변경은 Hushline과 Workbench의 Tauri 백엔드 명령 및 event sink까지 동시에 검증해야 하며, 단지 새 HTTP Workbench 클라이언트를 쓰려는 이유로 이 계약을 확장해서는 안 된다.

## Workbench: 새 HTTP/WebSocket server-client seam

`@yoophi/workbench-client`는 위 ACP 패키지와 다른 새 seam이다. OpenAPI 생성 타입과 `OperationMap`을 바탕으로 HTTP call client, 인증 연결, event stream client를 내보낸다. 데스크톱이 메모리 안의 짧은-lived `baseUrl`/token/incarnation을 제공하면 connection은 `/v1/system/handshake`로 protocol version을 협상하고, token 수명의 80%에 갱신한다. 연결 상실 시 250ms에서 10초까지 jittered backoff로 재연결하고, 반복 실패 뒤 `disconnected` 상태를 보이되 재시도는 멈추지 않는다. `serverEpoch` 변경은 listener에게 전달한다.

Event client는 스트림마다 WebSocket 하나를 열고, cursor를 각 listener가 **반영 완료한** 최솟값으로 유지한다. listener 실패, retention gap, epoch 변경은 snapshot `onReset`으로 재동기화하며, 다른 listener의 진행을 막지 않는다. 따라서 call/event 재시도나 cursor semantics는 UI에서 임의로 재구현하지 말고 이 계층의 테스트된 경로를 사용해야 한다.

Agentic Workbench는 부팅 시 desktop connection 정보, handshake, network-delivery 선언이 모두 성공하면 `workbench-client` 기반 HTTP transport를 한 번 선택한다. 외부 서버 모드에서 실패는 `failed`이고 Tauri 호환 경로로 넘어가지 않는다. embedded 모드만 compat transport를 허용한다. 성공한 네트워크 창은 끊김 후 재연결하며 경로를 바꾸지 않고, epoch 변경 시 창을 reload하여 재동기화한다. 이 선택 규칙이 구형 `@yoophi/agent-client` 호출과 혼동되지 않게 유지해야 한다.

`@yoophi/workbench-agent-client`는 이 HTTP seam 위에서 bench/session/conversation/permission 상태를 공유하려는 별도 고수준 클라이언트다. 현재 `apps/` source에는 이 패키지의 import가 없으므로, 소비자 없는 API를 기존 앱의 공식 연결 경로라고 문서화하거나 변경 검증을 생략하지 않는다.

**안전한 변경.** protocol/OpenAPI 변경에는 `pnpm --filter @yoophi/workbench-client generate`, 타입 검사, call/connection/event unit 및 integration 테스트를 포함한다. 특히 token 갱신, endpoint 재발견, epoch 변화, gap과 listener reset을 회귀시킨다. Agentic Workbench transport 변경에는 external/embedded 실패 분기와 exchange recovery integration 테스트를 추가로 확인한다. `workbench-agent-client` 변경은 package 자체 unit/integration 테스트를 실행하되, 실제 앱 소비를 도입할 때에만 해당 앱의 부팅·session UI 경계까지 확대한다.

## 변경 계획 체크리스트

1. **소비자를 manifest와 source import 둘 다로 확인한다.** manifest 의존성은 의도 또는 잔재일 수 있고, source import는 현재 실행 경로를 보여 준다.
2. **계약 방향을 고정한다.** `agent-client`는 Tauri command/event, `workbench-client`는 HTTP/WebSocket server contract다. 두 타입이 비슷해도 한쪽 transport를 다른 쪽에 재사용하지 않는다.
3. **도메인 규칙을 먼저 시험한다.** Git cursor/layout, Markdown parser/context, ACP registry cleanup, Workbench connection/event recovery의 focused test가 UI smoke보다 우선이다.
4. **그 다음 앱 어댑터를 시험한다.** Git Explorer command/React Query, Annotator UI injection 및 document reload, Hushline runId-filtered subscription, Workbench bootstrap mode를 확인한다.
5. **공유 API의 파급을 최소화한다.** 앱 전용 식별자, 저장 형식, UI primitive, Tauri command를 export surface에 넣기 전에 두 번째 독립 소비자와 명시적 계약 테스트가 있는지 확인한다.
