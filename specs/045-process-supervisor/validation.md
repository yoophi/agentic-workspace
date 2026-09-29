# 045 검증 기록

## 현재 scope와 증명 경계

이번 delivery는 macOS-only다. Linux/Windows 과거 actual evidence는 platform-evidence의 후속 보존 섹션에 있다. T010 macOS entitlement/event-gap/crash/identity/설치본은 PENDING이며 production consumer는 이 crate를 아직 참조하지 않는다.

## 독립 output foundation

- 최초 미구현 import compile red: exit101 (`/private/tmp/aw-045-output-red.log`). 통과 test 근거가 아니다.
- 최초 정책 11/11, OCR 반영 뒤 13/13, 최종 Codex 반영 뒤 policy16/16 + isolated allocation1/1, filtered0, exit0.
- strict Clippy 해당 lib/test 범위 exit0, diff check exit0.
- dense JSON old parser peak139949 > declared32873로 red(exit101), streaming envelope visitor 수정 뒤 같은 예산 assertion pass. 입력과 측정 allocator는 in-memory이고 OS RSS/global budget/control latency를 증명하지 않는다.
- 100 MiB display는 in-memory chunks이며 실제 stdout/stderr/control/tree/reap requirement는 T037/T040/T041/T055에 유지한다.
- 기존 exact a5e51d6 CI36508483949 전체 success와 Rust workspace1049/0/7은 해당 이전 HEAD 증거다. 이후 foundation의 전체 gate로 확대하지 않는다.

## 전체 gate

현재 foundation HEAD에서 새 8단계 전체 gate를 실행한다. 각 명령 실패 뒤에도 실제 종료 코드를 저장하고 실패 단계에서 종료한다. 최종 결과는 종료 확인 후 추가하며 feature containment/app readiness를 대신하지 않는다.
