# 046 설계 조사

조회일 2026-09-29. 설계 결정은 실제 기능 통과 근거가 아니다.

## R1 — inventory와 writer는 파일별 lock 이상이다

**Decision**: server6JSON+ledger와 desktop3JSON의 allowlist를 enum으로 고정하고 각 writer admission을 snapshot fence에 참여시킨다. 아직 production fence는 없다.
**Rationale**: `data_paths.rs:25–46`, `fs/acp_session_store.rs:29`, `fs/orchestration_store.rs:27`의 server 경로와 AW `json_appearance_preferences_repository.rs:17`, `json_session_window_state_repository.rs:26`, `json_worktree_workspace_layout_repository.rs:20`의 desktop 경로를 확인했다. aggregate lock은 coordinator instance, ACP io_lock은 store instance, orchestration boundary는 process 안의 normalized path, SQLite는 connection mutex다. 파일별 lock 취득만으로 JSON apply→ledger completion 중간을 배제하지 못한다.
**Alternatives**: owner.lock만 취득하거나 mutation HTTP만 차단하는 방식은 거절한다. read recovery·bootstrap migrate/GC/reconcile·outbox ack·ACP session save·orchestration retry/hook·desktop window close/bounds도 write다.

읽기 전용 research agent가 위 경로와 `intent_first.rs:138–160/245–260`, `workbench_runtime.rs:285–294/365–375/397–401`, orchestration runtime writer, AW window_manager bounds save를 대조했다. 별도 테스트·쓰기 없음. 경로/라인은 설계 입력 시점의 evidence이며 inventory test로 drift를 잡는다.

## R2 — SQLite snapshot과 AW 전체 epoch

**Decision**: future live adapter는 SQLite Online Backup API 완료/finish 오류를 관측하고 output DB를 독립 검증한다. AW 전체 writer가 정지된 epoch 안에서 JSON과 SQLite snapshot을 만든다. SQLite snapshot 하나만으로 전체 epoch를 주장하지 않는다.
**Rationale**: 공식 [Backup API](https://sqlite.org/backup.html)는 destination snapshot과 lock/error 처리를 설명한다. [corruption 안내](https://sqlite.org/howtocorrupt.html)는 사용 중 DB 복사·journal 취급 위험을 다룬다. [VACUUM INTO](https://sqlite.org/lang_vacuum.html)는 대안이나 output durability와 source fence를 별도로 검증해야 한다. SQLite API 채택과 rusqlite backup feature 사용은 구현 전에 현재 dependency/API를 확인한다.
**Alternatives**: live main DB cp/WAL 누락, runtime bootstrap을 verifier로 사용(migrate/GC/reconcile side effect)은 거절한다. offline immutable fixture DB의 read-only 검사만 독립 foundation에 허용한다.

## R3 — maintenance와 quiescence

**Decision**: backup/restore production admission은 045 T010/T016 실제 정리 증거와 maintenance writer inventory 완료 뒤다. long operation 시작/조회/취소를 분리하고 activity reservation을 idle blocker로 둔다.
**Rationale**: 현 WorkGate shutdown drain은 재개 가능한 maintenance가 아니며 shutdown hook도 저장한다. server owner.lock은 escaped child 종료나 desktop writer 정지를 증명하지 않는다. snapshot 전에 accepted side effect를 종료/판정하고 run/terminal·orchestration·outbox writer를 drain한다. desktop은 별도 generation-scoped fence ack가 필요하다.
**Alternatives**: 관측 없는 강제 stop, stale lease timeout만으로 fence 승인, degraded partial backup을 전체 성공으로 표시하는 방식을 거절한다.

## R4 — archive와 commit generation

**Decision**: 첫 형식은 압축 없는 bounded manifest+entry stream 후보다. artifact path는 inventory ID에서 유도하고 임의 경로를 받지 않는다. 독립 verifier는 filesystem 쓰기/서버 bootstrap 없이 manifest와 entry를 검사한다. 실제 restore는 private staging generation을 검증하고 durable activation pointer로 한 generation만 선택하는 후보다.
**Rationale**: 여러 기존 파일 rename은 crash-atomic하지 않다. 모든 reader/writer의 generation resolution과 재시작 recovery가 선행돼야 한다. 현재 DataPaths/Tauri adapter는 아직 기존 root를 직접 사용한다.
**Alternatives**: 기존 root 덮어쓰기·owner.lock inode 교체·live SQLite handle 유지한 restore·manifest hash만으로 semantic validation 대체를 거절한다.

## R5 — credential와 사용자 metadata

**Decision**: workbench/server 전체, logs/cache/raw events/외부 repo는 payload allowlist 밖이다. 사용자 prompt/settings는 private metadata로 유지한다. runtime owner token/ticket은 절대 archive하지 않는다. agent-run-settings의 `command_overrides.global_env`와 `profiles[*].env`는 credential-bearing 설정일 수 있어 production export의 explicit projection/재설정 계약이 필요하다.
**Rationale**: 실제 AgentRunSettings는 env map을 저장한다(`domain/agent_run_settings.rs:58–89`). 파일 전체 복사 후 credential sentinel0을 주장하면 틀린다. secret 이름 heuristic으로 검출하지 않는다. 첫 production projection은 env **값**을 제외하고 manifest에 typed omission과 재설정 필요 profile을 기록하며, restore에서 별도 ReconfigurationRequired가 direct/legacy/global/profile 모두의 command resolution 전에 적용되며 profile.enabled invariant는 유지한다. 키/사용자 metadata를 진단에 출력하지 않는다. 자유 prompt에 사용자가 적은 문자열까지 credential 검출이 완전하다고 주장하지 않는다.
**Alternatives**: env 값을 plaintext archive, 전체 settings 파일 생략, 조용히 env 제거 후 성공 실행은 거절한다. 암호화 export/secret reference 기능은 이 credential exclusion 계약을 바꾸는 별도 사용자 결정이다.

## 미입증 항목과 admission 판정

- macOS T010 entitlement/event/crash/identity/installed evidence PENDING.
- live maintenance 모든 writer/desktop ack 및 crash-safe generation selector는 미구현이다.
- production redaction/projection과 profile 재설정은 미구현이며 independent archive fixture 통과로 완료하지 않는다.
- 현 branch는 unmerged045 6e4bf30에 stack된다. 046 독립 foundation을 추후 다른 base로 분리할 경우 source tree/최소 dependency 재검토와 OCR→Codex/검증을 다시 판정한다. 지금 squash/main sync하지 않는다.

독립 후보는 inventory model/manifest grammar/checksum/shape/quota verifier와 immutable fixture 검사뿐이다. live freeze/restore/CLI production wiring은 설계 리뷰가 dependency를 확인한 뒤에도 T010 gate를 만족해야 한다. 연구의 unknown을 PASS로 숨기지 않으며 다음 OCR→Codex 설계 리뷰의 명시 항목으로 전달한다.

## Host 후속 — ledger credential duplication

settings save는 DTO를 ledger result_json으로 저장한다. source handler94–98, intent_first complete 및 sqlite_ledger result_json 경로를 읽기로 확인했다. 따라서 env exclusion은 settings projection만의 작업이 아니다. closed operation/schema 기반 staged ledger projection과 원 idempotency identity/state 보존, restored-result의 명시적 versioned replay와 재설정 gate를 함께 구현하는 prerequisite다. 독립 structural verifier는 이 semantics를 검증 완료라 주장할 수 없다. production export는 계약/회귀 증거 전 fail-closed이며 이 미완료를 tasks에서 추적한다.

## R6 — immutable fixture SQLite 경계

2026-09-29 공식 [SQLite URI](https://www.sqlite.org/uri.html)의 `immutable=1`은 read-only지만 locking/change detection을 생략하며 실제 파일이 바뀌면 잘못된 결과가 가능하다고 설명한다. 따라서 test-hooks 경로에서 caller가 배타적으로 소유하고 닫은 immutable fixture에만 사용하며 live root를 받는 production verifier로 연결하지 않는다. URI path의 `?/#/%`를 포함한 bytes를 percent-encode하고 mode=ro/read-only flag를 같이 쓴다. WAL/SHM/journal가 있는 fixture는 거절한다. [PRAGMA integrity_check](https://www.sqlite.org/pragma.html#pragma_integrity_check)는 구조 검사의 근거이며 모든 application reference/projection·snapshot epoch를 대신하지 않는다. 현재 inspect 결과는 selected schema/reference report일 뿐 SemanticArchive/RestorableBackup이 아니다. Production no-follow/identity-safe immutable handle의 계약은 gated adapter 과제로 유지한다.

### R6 후속 후보 — owned SQLite image

현 file-backed inspector와 immutable payload owner를 연결할 안전한 read-only image 경로는 아직 구현하지 않았다. 기존 로컬 rusqlite0.40.2의 serialize 모듈과 공식 [sqlite3_deserialize](https://www.sqlite.org/c3ref/deserialize.html)를 2026-09-29 조회했다. 공식 API는 WAL image를 그대로 deserialize하면 CANTOPEN이고 byte18/19 rollback-mode materialization 대안을 명시한다. 이 후보는 원본 digest/bytes를 보존하고 typed compatibility·정확한 copied-image 수명/실패 cleanup·SQLite allocation을 검증해야 한다. 이번 변경은 serialize feature/unsafe 코드/원본 header 변이를 추가하지 않았다. file-backed v3 통과를 owned image 검증 통과로 확대하지 않으며 이 미해결을 T008에서 추적한다.

### R6 구현 후 상태

위 owned-image 미구현 문단은 후보 조사 시점의 기록이다. 현재 test-hooks의 serialize 기반 private copy 및 same-owner bound report는 후속 커밋/validation에 구현·검증되어 있다. 원본 hash/header는 불변이며 source capture/quiesce/provenance·native heap·전체 projection/replay는 미입증이다. original layout 비교를 위해 입력이 아닌 별도 빈 in-memory reference에 원 static v1/v2/v3 DDL을 적용한다. general migration/equivalence를 구현한 것이 아니며 production gate를 바꾸지 않는다.
