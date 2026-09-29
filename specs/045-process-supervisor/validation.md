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

### gate-1 (`64f30ee`) 실패와 macOS fixture 조사

`/private/tmp/aw-045-foundation-gate-1/status.txt`: fmt0/clippy0/cargo-test101. cargo process 실제 exit101이며 같은 값이 status에 보존됐다. 이후 5단계는 미실행이다. platform_feasibility의 `keeper_only_hard_kill_leaves_an_unattributed_env_clear_descendant`, `server_and_keeper_hard_kill_leave_the_env_clear_descendant_for_recovery`가 line156 PID handshake timeout으로 실패(8pass/2fail). output16/allocation1은 각각 pass이며 containment PASS로 확대하지 않는다.

같은 failing tests targeted2/2(exit0, filtered8) 및 gate의 exact binary `platform_feasibility-86fa3af8db92e902` 전체 병렬10/10(exit0, filtered0)은 통과했다. 원래 실패의 spawn/exec 단계 stderr가 없어 cold exec/스케줄링/병렬 부하를 원인으로 확정하지 않는다. PID 경로는 PID+nanos로 분리되며 keeper/server fixture와 결과 환경 전달을 대조했다. 원인 재현은 미확정이다.

macOS fixture의 기존 1초 예산을 유지하면서 entry→keeper/descendant spawn→PID 기록 stderr, handshake elapsed와 parent exit 상태를 추가했다. PID 관측 전 실패해도 test-owned stdin control lease의 EOF로 fixture 역할/escaped child를 끝내며, 부모 hard kill 뒤 부정 증거 관측 동안은 test가 writer를 유지한다. 이는 실제 containment 전략이 아니다. 의도적 missing PID directory 회귀는 parent write failure·동일 descendant identity 생존→lease close→identity 소실을 검증했다. 수정 native macOS suite11/11(filtered0/exit0), handshake239/249ms 및 nested20ms; strict Clippy의 macOS unused helper 지적은 cfg 분리 뒤 exit0. timeout/skip/threshold 변경 없음. 로그 `/private/tmp/aw-045-platform-{failure-repro,gate-binary-repro,diagnostic-suite,handshake-suite,handshake-clippy}.log`.

### gate-2와 frozen 의존성 복구 (`ffd8a00`)

`/private/tmp/aw-045-foundation-gate-2/status.txt`는 fmt0/clippy0/cargo-test0/check-types1을 보존한다. Rust workspace all-targets는 **1067 passed/0 failed/7 ignored**, 실제 exit0이다. check-types는 assertion이 아닌 `node_modules/turbo/bin/turbo` MODULE_NOT_FOUND로 중단했다. packageManager는 pnpm@9.10.0, lockfileVersion9.0이다. PATH pnpm9.15.5의 `install --frozen-lockfile` exit0으로 설치를 복구했고 후속은 corepack pnpm9.10.0을 사용했다. 소스와 lock 변경 없이 pnpm-lock blob `22c92f0a11d6d244748a7e508099337a5f2eda94`를 유지했다.

동일 HEAD의 `/private/tmp/aw-045-foundation-gate-2-frontend-retry/status.txt`에 check-types/test/build/client-integration/AW-integration 모두 exit0과 complete를 기록했다. 앞 세 Turbo 단계는 cache hit이며 새 실행으로 표현하지 않는다. 실제 client integration7/7, AW integration14/14이다. 이 결과와 gate2 Rust를 합쳐 같은 코드의 8단계 모두 exit0으로 평가한다. 기존 실패 로그는 보존하며 이 증거는 이후 parser 수정본이나 macOS containment 성공으로 확대하지 않는다. 환경 기록은 frontend-retry/environment.txt, 설치 로그는 `/private/tmp/aw-045-foundation-dependency-install.log`다.

### final OCR 재검토 후 회귀

입력 efbc154..ffd8a00에서 payload 문자열 검증 누락을 재현했다: invalid UTF-8 frame이 정상 전달되어 targeted1 failed/16 filtered/exit101. `IgnoredAny`를 recursive validating visitor로 바꾸고 nested params/result/error-data/unknown field의 invalid UTF-8 및 lone surrogate 뒤 정상 frame 미전달을 검사한다. 수정본 policy17/17 + allocation1/1, filtered0/exit0 (`/private/tmp/aw-045-output-final-ocr-{red,green}.log`). heap 예산은 유지하며 call stack은 serde_json 기본 nesting limit128로 별도 제한한다. 최종 코드 Codex 리뷰와 후속 gate는 아직 미완료다.

### 최종 gate-3 (`f68c145eddde0d0434a8665ef4ba97d062863ecb`)

`/private/tmp/aw-045-foundation-gate-3`는 clean tree에서 CARGO_INCREMENTAL=0, corepack pnpm9.10.0으로 실행했다. status의 fmt/clippy/cargo-test/check-types/pnpm-test/build/client-integration/AW-integration 모두 실제 exit0과 complete, 실행 handle62519도 exit0이다. Rust workspace all-targets는 **1068 passed/0 failed/7 ignored**(103 harness summary), policy17/allocation1/macOS platform11 포함이다. client integration7/7, AW integration14/14는 실제 실행이다. TypeScript13/test12/build5 Turbo task는 기존 동일 input cache hit이며 신규 실행이라 주장하지 않는다. source/lock의 환경 복구 외 변경 없이 이 HEAD의 새 parser를 포함한 Rust 전체를 통과했다.

이후 문서 기록 commit은 code tree를 바꾸지 않는다. gate1 최초 handshake 원인은 여전히 미재현이며 diagnostics/lease regression과 final parallel suite 통과를 구분한다. production containment나 release readiness는 미완료다.
