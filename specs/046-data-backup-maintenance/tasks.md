# Tasks: 데이터 backup·migration·maintenance

Input: spec/plan/research/data-model/contracts, OCR High1/Medium2 및 Codex High2 + host ledger finding 반영. 이번 delivery macOS-only. 실제 045 T010/T016 PENDING이며 production migration을 우회하지 않는다.

## Phase 1: Setup — 독립 inventory

- [x] T001 `crates/workbench-core/tests/backup_inventory.rs`에 server7/desktop3 폐쇄 inventory, 유일 경로/owner, runtime credential/log/외부 source 제외 및 source DataPaths/native adapter parity 회귀를 먼저 작성한다
- [x] T002 `crates/workbench-core/src/domain/backup.rs`와 `domain/mod.rs`에 filesystem 의존 없는 StoreId/owner/path/presence/schema/projection inventory DTO를 구현한다

## Phase 2: Foundational — 독립 archive 후보

독립 구현 admission은 T001–T008만이다. live root/store writer/production command를 참조하지 않는다.

- [x] T003 `crates/workbench-core/tests/backup_manifest.rs`에 duplicate/unknown/missing store, absent/empty/legacy ledger, limits/overflow/shape/schema/diagnostic sentinel 회귀를 먼저 작성한다
- [x] T004 `crates/workbench-core/src/domain/backup.rs`의 typed data와 `crates/workbench-core/src/application/backup_manifest.rs`의 wire decoder에 strict manifest, typed StructuralArchive 단계와 validated limits를 구현한다. SemanticArchive/RestorableBackup 암시 승격을 금지한다
- [x] T005 `crates/workbench-core/tests/backup_archive.rs`와 `backup_memory.rs`에 split/exact/truncated/oversized/invalid UTF-8/hash/bijection/trailing EOF/cancel 및 bounded allocator 회귀를 먼저 작성한다
- [x] T006 `crates/workbench-core/src/application/backup_verification.rs`와 `application/mod.rs`에 bounded uncompressed framing/hash streaming verifier를 구현한다. 실패 뒤 성공/callback continuation 금지와 explicit resource budget을 유지한다
- [x] T007 `crates/workbench-core/tests/backup_schema.rs`에 immutable fixture의 원래 JSON domain schema/reference 및 file-backed SQLite read-only v2/v3/newer/corrupt/close-reopen/no-write 회귀를 작성한다
- [ ] T008 `crates/workbench-core/src/infrastructure/backup/schema_verifier.rs`에 fixture-only read-only semantic validator를 구현하고 StructuralArchive와 SemanticArchive를 분리한다. runtime bootstrap/migrate/GC/reconcile 호출 금지

## Phase 3: US1 — 일관된 실제 backup (P1, gated)

Goal: 모든 파일을 한 snapshot epoch에 연결한다. Independent Test: server/background/desktop barrier write와 실제 macOS child quiescence에서 mixed snapshot0.

- [ ] T009 [US1] `specs/046-data-backup-maintenance/review-ledger.md`에 045 T010/T016 및 production quiesce prerequisite, writer/selector/native compatibility admission의 실제 근거를 고정한다. 이것이 미완료면 T010 이후 실행 금지
- [ ] T010 [US1] `crates/workbench-host/tests/maintenance_snapshot.rs`에 pending→JSON→ledger complete, accepted close→Draining→지연 release, hook reserve/transfer/cancel/retry, read-recovery/outbox/GC/ACP/background writer barrier를 작성한다
- [ ] T011 [US1] `crates/workbench-core/src/ports/backup_store.rs`와 `crates/workbench-host/src/maintenance.rs`에 root/sublease admission, idle blocker, accepted effect drain 및 durable control journal/resolver CAS를 구현한다
- [ ] T012 [US1] `apps/agentic-workbench/src-tauri/src/infrastructure/window_manager.rs`와 native JSON adapters에 desktop generation fence/ack를 연결하고 close/reconnect/server crash에서도 명시적 release 전 write0을 검증한다. legacy nonparticipant writer를 거절한다
- [ ] T013 [US1] `crates/workbench-core/src/infrastructure/backup/snapshot.rs`에 Frozen epoch의 JSON/SQLite Online Backup API complete/finish/error 및 integrity snapshot을 구현하고 live main-file 단순 copy를 거절한다
- [ ] T014 [US1] `crates/workbench-core/src/infrastructure/backup/export.rs`에 owner-only private archive stage/fsync/verify/atomic publish와 no-follow/identity/hardlink/source replacement 검증을 구현한다
- [ ] T015 [US1] `crates/workbench-core/tests/backup_snapshot.rs`에 전체 inventory/참조/epoch/SQLite WAL 및 missing-store 기본값 parity와 schema compatibility를 검증한다

## Phase 4: US2 — restore/migration/rollback (P1, gated)

Goal: crash 후 이전 또는 완전한 새 generation만 서비스한다. Independent Test: 단계별 process/storage fault와 실제 release restore 후 비교·child0/reap0.

- [ ] T016 [US2] `crates/workbench-host/tests/maintenance_restore.rs`에 active/pending blockers, Frozen ack 뒤 server crash→desktop close/reconnect→pre-bootstrap resolver, late release/commit winner 양쪽 race를 작성한다
- [ ] T017 [US2] `crates/workbench-core/src/infrastructure/backup/generation_store.rs`에 private staging, decision marker, activation pointer, fsync/ambiguous publish 재조회, CAS/rollback operation을 구현한다
- [ ] T018 [US2] `crates/workbench-core/src/infrastructure/data_paths.rs`와 AW native data-path adapters에 generation selector를 연결하고 root/owner.lock/runtime control directory 교체를 금지한다
- [ ] T019 [US2] `crates/workbench-host/src/lifecycle/server.rs`에 bootstrap migrate/GC/recovery 이전 maintenance resolution과 ledger/revision/appearance cache reopen 및 readiness gate를 연결한다
- [ ] T020 [US2] `crates/workbench-core/src/infrastructure/backup/credential_projection.rs`에 설정 env 및 typed ledger result credential projection을 구현하되 identity/key/fingerprint/state/revision을 보존한다. unknown result는 fail-closed, source DB 수정/NotApplied 위장/key 삭제 금지
- [ ] T021 [US2] `crates/workbench-core/src/domain/backup.rs`, `crates/workbench-core/src/application/run_service.rs` 및 agent child/direct/legacy/global/profile entry에 별도 ReconfigurationRequired CAS를 구현한다. built-in enabled invariant를 유지하고 resolution 전 모든 affected launch를 차단한다
- [ ] T022 [US2] `crates/workbench-protocol/src/operations/backup.rs`(예정)의 restored-result/public retry 계약과 `crates/workbench-core/tests/backup_replay.rs`에 projected applied result의 same-key/new-key/old-client compatibility·secret omission·재설정 성공/취소/stale generation 회귀를 정의·검증한다
- [ ] T023 [US2] `crates/workbench-core/tests/backup_restore_crash.rs`에 disk-full/read-only/corruption/rename/fsync/commit-before-response/process kill/file-backed reopen 및 migration rollback을 실행한다. power-loss/실제 filesystem 보장 범위는 별도 기록한다

## Phase 5: US3 — public CLI operation (P2, gated)

Goal: 장시간 작업을 기다리지 않는 시작/조회/취소와 멱등 재시도. Independent Test: same-key 응답 유실·unknown 재조회와 상태/cancel responsiveness.

- [ ] T024 [US3] `crates/workbench-protocol/src/operations/backup.rs`와 `crates/workbench-core/src/application/handlers/backup/mod.rs`(예정)에 typed backup list/create/verify/restore/status/cancel operation contract와 stable errors/outcomes를 추가한다
- [ ] T025 [US3] `apps/aw-cli/Cargo.toml`·`apps/aw-cli/src/main.rs`(예정 신규 composition)와 `apps/agentic-workbench-server/src/main.rs`에 application port 기반 CLI를 연결하고 새 daemon 중복 launch 없이 operation을 조회/재시도한다
- [ ] T026 [US3] `crates/workbench-host/tests/backup_operations.rs`에 async early response/long completion, same-key replay, pre/postcommit cancel·unknown 적용, idle blocker와 status/cancel responsiveness를 검증한다

## Phase 6: Polish / 전체 evidence

- [ ] T027 `docs/workbench-data-backup.md`에 inventory, credential omission/재설정, maintenance/restore/rollback 및 branch/PR 의존성을 한국어/Mermaid로 문서화한다
- [ ] T028 `specs/046-data-backup-maintenance/validation.md`에 실제 macOS 설치본 backup→verify→restore→restart의 전체 metadata 비교·child/reap·credential reissue/launch gate 증거를 기록한다
- [ ] T029 `specs/046-data-backup-maintenance/review-ledger.md`에 최종 code OCR delegate→유효 지적 반영→Codex --wait→유효 지적 반영과 전체 diff coverage를 기록한다. 독립 partial milestone도 전체 완료와 구분한다
- [ ] T030 `specs/046-data-backup-maintenance/validation.md`에 최종8단계 gate, exact HEAD/test counts/actual exits와 체크리스트를 기록한다. 실패 단계 뒤에도 exit를 항상 남긴다
- [ ] T031 `specs/046-data-backup-maintenance/review-ledger.md`에 045/046 branch dependency 해소, 최종 PR exact HEAD CI, squash merge/main checkout-pull 증거를 기록한다. foundation 완료로 전체 scope 축소 금지

## Dependencies / execution

T001→T002→T003→T004→T005→T006→T007→T008은 독립 fixture 순서다. T007은 원 schema 및 부정 fixture 시험 작성·실행 완료이며 T008은 selected fixture report, native 원 모델 parity3 및 immutable payload 소유권/hash binding3 시험을 구현했다. 동일 owned image에 bound SQLite/JSON report, selected nested 참조 및 cross-store run evidence 분류를 추가 진행한다. full fixture schema/reference·lifecycle별 cross-store admission/credential projection·SemanticArchive boundary는 아직 완수하지 않았다. 실제 repository/설치본 restore parity는 gated T015/T028에서 검증한다. credential projection/replay 전 SemanticArchive 승격은 없으며 이것은 T020/T022의 production prerequisite와 구분한다. T009는 045 T010/T016 실제 gate에 의존하며 문서만으로 완료할 수 없다. T010–T015(US1), T016–T023(US2), T024–T026(US3), T027–T031 순서로 진행한다. cross-domain parser/validation root들은 full schema/projection 및 trusted provenance 전 RestorableBackup을 발급하지 않는다.

병렬 가능한 후보는 prerequisite 완료 뒤 서로 다른 부정 fixture/원문 대조뿐이며 이번 writer/test executor는 host 하나다. US1 snapshot fixture와 US2 crash fixture도 shared runtime 조립이 고정된 뒤에만 병렬 가능하다. 두 리뷰는 항상 OCR 반영 후 Codex 순차 실행한다.

## Implementation strategy / done boundary

먼저 T001–T008 isolated foundation을 구현하고 milestone OCR→Codex 및 affected checks를 실행한다. 이 결과는 US1 실제 backup 또는 feature 완료가 아니다. macOS 외부 prerequisite는 별도 진행 상태를 보존한다. scope/task를 skip/threshold 완화·전체 목표 축소로 완료하지 않는다. 045·046 PR/merge 순서는 실제 branch dependency와 readiness가 모두 입증된 뒤다.


## T008 concrete remaining inventory (7/31 유지)

아래는 새 task행이 아닌 기존 T008의 내부 잔여다. 완료7/잔여24 집계는 `^- checkbox Tddd` 실제31행으로 유지한다.

| 영역 | 현재 근거 | T008 잔여 / 독립 구현 조건 |
|---|---|---|
| 원 JSON schema | original core DTO/native wire parity, 중복/shape quota | 원 typed nested scalar/enum·defaults와 원 reader의 IgnoredAny observation을9개 JSON 및 known ledger DTO/fault에 추가했다. unknown/skip legacy member는 원 bytes를 보존한 수량이며 dynamic env/width map·opaque fault.details를 임의 unknown으로 분류하지 않는다. fixture 정적 disposition은 유한 inventory로 고정하며 future schema는 typed reject, unsupported replay/ledger 및 projection-sensitive opaque는 Rejected다. 실제 projection/provenance/runtime admission은 남아 있다. |
| in-store reference / replay metadata | task/report/input/notification 소유 관계, task/generation DAG | known original operation의 dispatch/main/report/replay 참조와 원 producer 회귀10개를 구현했다. 원8종 replay registry와 unknown operation Rejected 정책을 유한 inventory에 고정하며 unsupported metadata/key/result를 보존한다. future compatible operation-specific policy는 아직 지원하지 않는다 |
| lifecycle cross-store | same owner9 JSON 검사, ACP↔orchestration matched/different/unscoped/missing evidence | Starting/Active/Retained presence·manual adoption/history·pending/stale/legacy Accepted delivery evidence 및 회귀를 구현했다. field presence를 physical liveness/idle readiness로 전환하지 않는다. settings profile missing/disabled/duplicate/normalization은 실제 selected Compatible/CompatibilityRequired/Rejected와 lifecycle disposition으로 판정했다. retained missing history는 허용하되 Starting/Active/pending은 external proof 필요다. 원 domain별 정적 reader/service 정책을 유한 inventory와 실제 회귀로 채우고, full semantic promotion 및 실제 runtime proof는 남아 있다 |
| SQLite 원 schema/references | same owned image·shape/integrity/scalar/JSON·outbox parent/event 검사 | 실제 v1/v2/v3 original layout/CHECK/FK/index predicate와 publication winner/result/outbox 관계, 원 key/request·principal/operation/revision/Durable scope evidence를 구현했다. 원 Durable14종 output/fault shape와 operation state/result/aggregate revision 관계를 추가했다. unknown contract와 모든 result의 아직 미완료 projection/replay admission 수량을 same-owner report에 보존하며 full admission capability를 발급하지 않는다 |
| semantic boundary | StructuralArchive와 bound fixture report 분리·Semantic/Restorable 미발급 | same-owner declared known env exclusion 검사(원 env entry 불일치/unknown·opaque UnsupportedSchema)를 추가했다. 이는 부분 evidence이고 source omission 수량/scope·selected lifecycle/profile/legacy 정적 정책의 실제 판정을 추가했으나 full compatibility·restored-result admission을 완수한 capability가 아니다. 위 검사 결과·projection proof·lifecycle disposition을 동일 owner에 묶는 완전한 admission 조건. T020/T022 실제 export/projection/replay와 T015/T028 실제 restore parity는 별도 gated 과제로 남기고 미입증 전 capability를 발급하지 않음 |

원 graph/replay 및 lifecycle evidence를 cohesive 변경으로 묶어 구현·검증했다. OCR→Codex 반영 뒤 현재 원 SQLite layout/typed output·aggregate 관계 및 JSON legacy/profile evidence를 추가했다. [유한 reader-policy inventory](reader-policy-inventory.md)의10 store/원 함수별 조건으로 정적 작업을 닫는다. 이번 변경은 orchestration read_all legacy schemaVersion/Accepted clone 변환의 explicit compatibility와 unknown replay/ledger·projection-sensitive opaque fail-closed decision 및 원 historical reader 대조를 함께 구현한다. 실행 결과와 순차 리뷰는 review-ledger에 별도로 기록하며 그 전 완료 증거로 간주하지 않는다. current typed JSON reader defaults와 contemporary create/update 규칙을 historical read 의미와 혼동하지 않는다. source projection/omission·versioned restored replay 및 full admission boundary는 미완료다. 완전한 policy 전 SemanticArchive를 발급하지 않는다. production data freeze/migration/restore·045 T010/T016 gate는 바꾸지 않는다.
