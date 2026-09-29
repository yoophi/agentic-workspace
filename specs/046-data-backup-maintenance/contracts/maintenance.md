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
5. 모든 server/desktop reader가 selector를 다시 resolve하고 ledger/revision/appearance cache를 rebuild한다. 제외 env profile은 재설정 전 실행 금지다. readiness는 completed reopen/credential reissue 뒤다.
6. crash 후 pointer+durable journal을 authoritative하게 재조회한다. publish 전 staging은 abort/retry, publish 후는 applied winner이며 재개/명시 rollback을 한다. 늦은 cancellation/resolver는 CAS로 winner를 뒤집지 못한다. rollback도 새 operation/generation으로 검증한다.

현재 path adapters가 root를 직접 사용하므로 selector adoption은 실제 production migration이며 지금 구현하지 않는다. pointer 구조·fsync 실패/ambiguous commit·power-loss scope는 actual macOS filesystem fixture와 리뷰로 확정해야 한다. 단순 sequential rename 시험으로 전체 crash 계약 PASS를 주장하지 않는다.

## Public operation contract 후보

`aw backup list/create/verify/restore`와 status/cancel은 같은 typed application port를 호출한다. long create/restore는 durable operation ID/phase를 반환하고 completion을 따로 조회한다. same key+digest는 applied/unknown/notApplied와 기존 result를 replay, 다른 digest는 conflict다. cancel은 precommit abort와 postcommit recovery/rollback-required를 구분한다. 상태 확인·취소 reservation은 idle blocker를 유지하며 재시도에 새 daemon을 중복 생성하지 않는다. CLI 패키징/public operation catalog 연결은 기존 로드맵과 함께 gate 뒤 별도 구현한다.
