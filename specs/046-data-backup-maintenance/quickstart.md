# 검증 가이드 — fixture foundation7/31, 실제 기능 미완료

1. inventory source table과 발견된 writer를 data-model/research 및 실제 코드로 대조한다. 신규 file/writer 또는 alias access가 누락을 만들면 inventory gate가 거절하는 negative fixture를 계획한다.
2. 독립 verifier는 fixture bytes만 검사한다. exact/oversize/truncated/duplicate/unknown/collision/hash/schema/invalid-domain/EOF 뒤 bytes/cancel과 payload sentinel diagnostics0을 검사한다. 아직 존재하지 않는 test 명령을 통과 근거로 쓰지 않는다.
3. file-backed fixture 검사에는 close/reopen·현재 v2/v3 preservation/newer refusal·read-only no-write가 필요하다. runtime bootstrap을 부르지 않는다.
4. live maintenance/restore는 045 T010/T016 실제 prerequisite가 먼저다. server/background/desktop writer barrier와 accepted root→completion sublease transfer/drain, direct/legacy/global/profile 재설정 gate, projected-ledger same/new-key replay, active child/reap, stale ack와 generation winner 양쪽 race, frozen ack 뒤 server crash/desktop close/reconnect/새 bootstrap 사이 write0를 실행한다.
5. macOS staged filesystem fixture에서 permission/disk-full/rename/fsync/response-loss/process-crash를 단계별 주입하고 같은 key 재조회/rollback을 검증한다. release installation/power-loss 요구는 실제 근거를 별도 남긴다.
6. 구현 뒤 OCR delegate→지적 반영→Codex adversarial --wait→지적 반영→8단계 gate→PR exact HEAD CI→squash→main sync. 현재 branch는 미병합045 위에 stack됐으며 지금 merge하지 않는다.

설계 review 입력은 spec/plan/research/data-model/contracts/quickstart/checklist/ledger와 `.specify/feature.json` 전체다. OCR Markdown excluded 자동 통계를 수동 coverage와 분리한다. T001–T007 완료7/31이며 T008 partial이다. selected fixture policy/C-A1 및 checkpoint gate4를 validation/review-ledger에 기록했으나 full feature PASS는 아니다.
