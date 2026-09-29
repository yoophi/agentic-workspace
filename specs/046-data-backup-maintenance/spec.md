# Feature Specification: 데이터 backup·migration·maintenance

**Feature Branch**: `046-data-backup-maintenance`  
**Created**: 2026-09-29  
**Status**: 순차 설계 리뷰 반영 / 독립 fixture foundation 구현 중 (7/31, T008 partial; production 미완료)  
**Input**: AW 독립 HTTP/WS 서버 + thin desktop 전환의 전체 데이터 inventory, 일관된 backup, staging migration, restore/rollback 및 maintenance 경계를 완성한다. 이번 지원/배포 판정은 macOS Apple Silicon이다.

## User Scenarios & Testing

### User Story 1 — 복구 가능한 전체 AW metadata backup (Priority: P1)

사용자는 서버와 desktop이 소유한 데이터를 구분하고, 서로 모순되지 않는 시점의 backup을 만든다. 외부 Git/worktree 원본과 runtime 자격 증명은 archive에 들어가지 않는다.

**Why this priority**: 개별 `.bak`나 여러 파일 단순 복사는 업데이트 실패 뒤 전체 상태 복구를 보장하지 않는다.
**Independent Test**: 격리 데이터 fixture에서 inventory 누락·변조·quota·경로 공격을 거절하고 서로 연결된 JSON/ledger 데이터를 같은 snapshot으로 검사한다. live server에서 실행한 시험과 구분한다.
**Acceptance Scenarios**:
1. **Given** 연관된 프로젝트·run·orchestration metadata와 ledger, **When** backup을 생성하고 검증, **Then** 모든 필수 데이터가 한 maintenance epoch에 대응하며 검증된 archive만 성공으로 공개된다.
2. **Given** backup 동안 background writer 또는 mutation, **When** snapshot 경계 취득, **Then** write는 경계 앞에서 완료되거나 뒤로 밀리며 mixed snapshot은 성공하지 않는다.

### User Story 2 — 업데이트 실패 뒤 안전한 restore (Priority: P1)

사용자는 검증된 backup으로 이전 상태를 복구한다. 실행 중 작업을 몰래 중단하거나 파일을 절반만 바꾼 채 서버를 준비됐다고 표시하지 않는다.

**Why this priority**: 업데이트가 기존 metadata를 파괴하지 않고 복구 가능해야 한다.
**Independent Test**: 격리 staging/commit 경계의 단계별 crash와 disk-full/read-only를 주입하고 재시작 뒤 이전 또는 완전한 새 generation만 선택한다. 실제 process quiesce와 release restore는 별도 필수 검증이다.
**Acceptance Scenarios**:
1. **Given** active run/terminal/pending side effect, **When** restore 요청, **Then** 명시적 blocker와 drain/cancel 선택을 제공하고 정리 완료 전 commit하지 않는다.
2. **Given** 검증된 archive, **When** migration/commit 중 crash 후 재시작, **Then** durable 상태로 같은 operation을 재조회하고 부분 상태를 서비스하지 않으며 호환 rollback을 제공한다.
3. **Given** 더 새로운 지원 불가 schema, **When** 구버전 시작/restore, **Then** 원본을 수정하지 않고 typed compatibility 오류를 반환한다.

### User Story 3 — CLI에서 backup을 찾고 검증 (Priority: P2)

사용자는 `aw backup list/create/verify/restore`의 machine-readable 결과를 통해 archive 상태·진행·blocker·실패 후 복구 방법을 알 수 있다.

**Why this priority**: 자동화 caller가 실패와 응답 유실을 구분해 안전하게 복구해야 한다.
**Independent Test**: malformed archive/unknown operation/retry fixture의 stable outcome을 검사하며 장시간 snapshot은 background operation으로 관리한다.
**Acceptance Scenarios**:
1. **Given** 응답 유실 뒤 동일 operation/key 재시도, **When** 재조회, **Then** 새 restore를 중복 적용하지 않고 현재 durable phase/result를 돌려준다.
2. **Given** 손상되거나 경로가 탈출하는 archive, **When** verify/restore, **Then** target/root 밖 write 없이 오류를 반환한다.

### Edge Cases

WAL 변경, 없는 optional file, symlink/hardlink와 대소문자/Unicode 경로 collision, file 교체 경합, 누락/추가/중복 archive entry, zip bomb에 해당하는 oversized 선언/stream, checksum mismatch, cancel 직전·직후 commit, callback 실패, desktop 동시 write, 서버/desktop crash, stale maintenance lease, 이전 server escaped child, schema/build skew, runtime credential 재발급 실패를 포함한다.

## Requirements

### Functional Requirements

- **FR-001**: 실제 source-of-truth·파일 경로·owner·schema·write 경계를 포함하는 app-data inventory를 고정하고 미분류 데이터와 writer를 거절해야 한다.
- **FR-002**: server의 여섯 JSON과 ledger/outbox, desktop-local 세 JSON을 포함해야 한다. missing optional 상태도 manifest에 명시하며 사용자 metadata를 편의상 생략하지 않는다.
- **FR-003**: 외부 Git/worktree 원본, bearer/capability credential, descriptor/lock/log/executable cache는 backup에서 제외하고 restore 뒤 runtime credential을 새로 발급해야 한다. 사용자 prompt/settings/domain metadata는 비공개 데이터로 취급하고 owner-only 접근을 유지한다.
- **FR-004**: archive version·각 store schema/revision·artifact identity·logical snapshot epoch·size/hash·포함/부재 상태를 검증해야 한다. unknown newer schema는 원본 변경 없이 거절한다.
- **FR-005**: 모든 JSON/ledger/background writer와 desktop writer를 포함하는 일관된 snapshot 경계를 제공해야 한다. owner lock 하나만으로 consistency 또는 child cleanup을 주장하지 않는다.
- **FR-006**: live SQLite snapshot은 journal/WAL 정합성을 보존해야 하며 live DB 파일 단순 copy를 성공으로 처리하지 않는다.
- **FR-007**: archive path 탈출·symlink/hardlink·중복/collision·quota 위반을 bounded resource 사용으로 거절하고 archive bytes/prompt/credential을 진단에 노출하지 않는다.
- **FR-008**: maintenance는 새 mutation/idle shutdown을 차단하고 accepted writer를 drain한다. 상태 확인·진행·취소는 응답 가능해야 하며 긴 operation의 시작 응답이 전체 완료까지 묶이지 않는다.
- **FR-009**: restore/update는 active child·pending operation의 적용 결과와 정리 완료를 확인한 뒤 snapshot/commit한다. 미입증 macOS containment prerequisite를 우회하지 않는다.
- **FR-010**: preflight→snapshot→staging→validate→commit→readiness를 durable operation으로 관리하고 disk-full/read-only/corruption/cancel/crash 뒤 동일 key 재시도와 rollback 결과를 구분해야 한다.
- **FR-011**: 복수 store 교체는 recoverable generation/commit 판정으로 부분 상태 공개를 막고 fsync/atomic publication 및 crash recovery를 검증해야 한다. binary rollback과 schema restore는 같은 동작이 아니다.
- **FR-012**: backup list/create/verify/restore는 stable error·outcome·operation ID·blocker·재조회/취소 경로를 제공한다. unknown 응답은 실패 또는 성공으로 추측하지 않는다.
- **FR-013**: pure manifest/archive verifier와 격리 temp-store fixture의 결과를 live freeze/restore나 전체 feature 완료로 확대하지 않는다.

### Key Entities

InventoryEntry, SnapshotEpoch, BackupManifest, ArchiveEntry, MaintenanceReservation, BackupOperation, RestoreGeneration, CompatibilityDecision. 각 entity의 identity와 phase는 plan/data-model에서 구체화한다.

## Constitution Alignment

- **Monorepo boundary**: 공통 headless 검증은 crates/workbench-core, 실제 host maintenance는 workbench-host, CLI는 예정 apps/aw-cli, native desktop handshake는 AW adapter로 분리한다.
- **Frontend layering**: 신규 UI는 이번 설계에서 추가하지 않고 필요한 adapter/action만 기존 FSD 경계를 따른다.
- **Backend boundary**: port는 계약만, filesystem/SQLite는 infrastructure, workflow는 application, CLI/Tauri는 inbound로 제한한다.
- **Shared core vs UI**: archive fixture를 통해 공통 pure core를 먼저 검증한다. 새 shared UI/Storybook은 해당 없음이다.
- **Persistence and safety**: root/owner/identity·maintenance epoch·operation key·quota·권한 검증을 필수로 유지한다.
- **Documentation and Storybook**: 한국어 docs와 Mermaid, 실제 근거와 미완료 gate를 보존한다.

## Success Criteria

### Measurable Outcomes

- **SC-001**: inventory fixture에서 server 여섯 JSON/ledger와 desktop 세 JSON 및 모든 발견된 writer를 100% 분류한다.
- **SC-002**: 단계별 barrier write와 snapshot/crash 시험에서 mixed metadata·부분 generation 공개·동일 operation 중복 적용이 0회다.
- **SC-003**: 경로/변조/size/schema/credential sentinel 부정 fixture에서 외부 write 및 제외 credential 노출이 0회다.
- **SC-004**: 실제 macOS 설치본에서 backup→verify→restore→restart를 완료하고 metadata 비교와 child 정리·runtime credential 재발급을 입증한다.
- **SC-005**: OCR→Codex 순차 리뷰·유효 지적 반영·최종 8단계 gate 및 PR/CI/squash/main sync의 증거가 최종 코드에 연결된다.

## Assumptions

이번 delivery는 macOS-only이며 045 T010은 PENDING이다. 046은 045를 완료 처리하지 않는다. 첫 release는 로컬 owner-only backup이며 공유/원격 업로드·Linux/Windows 지원은 후속이다. 기존 데이터를 즉시 새 root로 옮기거나 format을 파괴적으로 바꾸는 것을 기본값으로 삼지 않는다. 외부 사용자 승인과 entitlement는 독립 prerequisite다.
