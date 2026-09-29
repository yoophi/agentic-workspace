# Maintenance / snapshot / restore 계약

## Hard prerequisite

실제 production storage freeze/restore와 child를 가진 source quiescence는 045 T010/T016의 macOS containment·recovery·wait/reap 및 해당 production integration 증거에 의존한다. escaped child는 owner.lock이나 server descriptor 소실로 완료라 판정하지 않는다. pure archive verifier는 이 admission을 열지 않는다.

## Writer admission

- user mutation과 blocking intent의 **pending→JSON apply→ledger result/outbox** 전체가 하나의 writer token을 소유한다. accepted 호출의 token은 caller drop으로 조기 해제되지 않는다.
- ACP session saver, orchestration runtime retry/hook/terminal/close release, bootstrap migration/GC/reconcile, JSON recovery read, ledger GC/publication dispatch ack도 동일 admission에 참여한다.
- desktop appearance/layout/window move/resize/close/recovery write는 generation-scoped participant fence를 사용한다. 신규 desktop 연결은 freeze 중 read-only로 admit하거나 stable maintenance error로 거절한다.
- Draining에서 신규 token을 거절하고 accepted token0, active/pending side effect 적용 판정, required child live0/unreaped0를 확인한다. lock order와 callbacks/reentrant saves는 implementation plan에서 deadlock fixture로 검증한다.
- participant ack는 operation+generation+instance identity에 묶인다. 늦은 ack/새 server epoch는 frozen winner를 바꾸지 못한다. disconnect/timeout만으로 ack 성공을 추정하지 않고 stopped writer의 실제 ownership 증거 또는 실패를 기록한다.

## Snapshot

Frozen fence guard가 모든 store capture의 수명을 소유한다. JSON 읽기와 SQLite snapshot 사이 write가 없고 각 schema/revision/cursor는 동일 epoch다. SQLite Backup API DONE/finish와 read-only integrity/schema check를 관측한다. archive가 fsync/검증/원자 공개되기 전 complete 결과를 저장하지 않는다. 취소/오류는 partial temp를 정리하고 participant reopen 또는 실패 상태를 명시하며 successful backup이라 표시하지 않는다.

## Restore commit / recovery

1. 인증된 owner/root/compatibility/preflight, space/permission 확인 및 durable same-key reservation.
2. production prerequisite, accepted effects/child quiescence와 server/desktop writer fence 확인. 모든 JSON/SQLite handle과 caches를 닫는다.
3. old generation을 그대로 두고 private staging에 verify된 immutable archive를 써서 migration/domain references/env projection을 검증한다. staged credentials는 runtime 재발급 준비이며 archive token을 사용하지 않는다.
4. staging files/directories와 operation decision을 durable flush한다. 단일 generation activation pointer를 atomic publish하고 directory durability를 확인한다. pointer publish가 commit linearization이다. previous generation과 owner.lock/runtime control directory는 덮지 않는다.
5. 모든 server/desktop reader가 selector를 다시 resolve하고 ledger/revision/appearance cache를 rebuild한다. 별도 ReconfigurationRequired 상태가 있는 모든 agent/run launch path는 재설정 전 실행 금지다. profile.enabled invariant는 유지하며 disabled profile로 이 상태를 대신하지 않는다. readiness는 completed reopen/credential reissue 뒤다.
6. crash 후 pointer+durable journal을 authoritative하게 재조회한다. publish 전 staging은 abort/retry, publish 후는 applied winner이며 재개/명시 rollback을 한다. 늦은 cancellation/resolver는 CAS로 winner를 뒤집지 못한다. rollback도 새 operation/generation으로 검증한다.

현재 path adapters가 root를 직접 사용하므로 selector adoption은 실제 production migration이며 지금 구현하지 않는다. pointer 구조·fsync 실패/ambiguous commit·power-loss scope는 actual macOS filesystem fixture와 리뷰로 확정해야 한다. 단순 sequential rename 시험으로 전체 crash 계약 PASS를 주장하지 않는다.

## Public operation contract 후보

`aw backup list/create/verify/restore`와 status/cancel은 같은 typed application port를 호출한다. long create/restore는 durable operation ID/phase를 반환하고 completion을 따로 조회한다. same key+digest는 applied/unknown/notApplied와 기존 result를 replay, 다른 digest는 conflict다. cancel은 precommit abort와 postcommit recovery/rollback-required를 구분한다. 상태 확인·취소 reservation은 idle blocker를 유지하며 재시도에 새 daemon을 중복 생성하지 않는다. CLI 패키징/public operation catalog 연결은 기존 로드맵과 함께 gate 뒤 별도 구현한다.

## Fence crash recovery ownership

Frozen ack는 해당 desktop process가 disconnect/server crash/close hook에도 write를 재개하지 않는 지속 fence 의무를 갖는다. 재개는 검증된 durable operation resolution+active generation/participant epoch의 명시적 release만 허용하며 heartbeat timeout을 성공 release로 쓰지 않는다. frozen 상태에서 server crash 후 새 server는 **bootstrap migration/recovery/GC 이전에** 별도 runtime control journal의 maintenance decision을 읽고 single-writer reservation을 취득해 모든 participant를 재확인한다. old desktop reconnect와 새 participant는 같은 reservation에 admit되며 legacy nonparticipating writer가 있는 상태를 freeze 성공으로 처리하지 않는다. 이전 권한/version을 거절하는 배포·native generation integration이 prerequisite다.

journal은 payload ledger 밖 `workbench/server/maintenance/`의 별도 durable control store 후보다. owner.lock/descriptor는 교체하지 않는다. lifecycle reservation CAS는 abort/resume/commit winner를 하나로 정하고, late release는 이미 committed generation 또는 더 새로운 freeze를 뒤집지 못한다. pointer와 journal의 부분 publish는 pointer authoritative 재조회로 판정하고 불명확하면 readiness를 닫는다. proof는 ack 뒤 server kill→desktop close/reconnect→새 bootstrap 사이 write0, old release→new freeze race, journal/pointer fault/reopen fixture다. 이 소유권/OS durability는 실제 platform 증거 전 PASS가 아니며 지금 production 구현을 허용하지 않는다.

## Accepted effect admission transfer

Draining의 신규 token 거절은 신규 **root operation**에 적용한다. 이미 accepted root의 durable reservation은 terminal hook/bench close release/retry/outbox ack 등 completion descendant가 끝날 때까지 유지한다. callback/worker 예약 전에 generation-scoped sublease를 atomic reserve하고 소유권을 넘긴다. 호출 응답/future 취소/parent lease drop과 sublease 획득 사이 drain count0 구간이 없어야 한다. accepted root의 sublease는 Draining 중에도 파생 가능하지만 Frozen winner CAS 이후에는 새 파생을 허용하지 않는다. 모든 sublease 종료 또는 durable resolver의 명시적 effect 판정 전 snapshot에 들어가지 않는다. long backoff/retry를 timeout으로 완료라 추측하지 않고 pending reservation을 reconcile/cancel-resolution한다.

barrier fixture는 accepted close→Draining→지연된 blocking release, root 응답/취소→hook 발급 전 pause, hook storage 실패/retry, 예약 transfer 미래 취소를 포함한다. root/sublease/queued completion 모두0이고 durable effects 판정이 끝난 경우에만 Frozen이 이긴다.

## ReconfigurationRequired launch policy

restore projection은 기존 profile.enabled를 바꾸거나 모든 built-in을 disable하지 않는다. 별도 generation/worktree/agent-scope reconfiguration record를 만든다. global_env omission은 해당 worktree의 전체 agent selection을 막고, profile omission은 해당 profile과 그것을 우회하는 explicit/direct command·legacy/global override 경로도 동일 owner/agent scope 판정을 받는다. 새로운 run entry는 command resolution **이전**에 이 정책을 검사하며 terminal/child task가 agent 설정을 소비하는 entry도 포함한다. unknown selection은 안전하게 거절하고 default fallback으로 우회하지 않는다.

해제는 명시적인 재설정/삭제 선택이 설정 저장 및 required-state CAS와 일관되게 commit된 뒤다. state는 crash/restart와 stale old-generation completion에 안전하다. restore 성공은 설정 omission과 이 정책 활성화를 명시하며 credential 복원 성공이라고 주장하지 않는다. 실제 public response·run/catalog/native 경로와 모든 selection regression은 gated task다.
