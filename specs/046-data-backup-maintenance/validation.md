# 046 독립 foundation 검증

## 범위/출처

branch `046-data-backup-maintenance`는 미병합045 `6e4bf30`에 stack된다. production store/freeze/backup/restore/CLI는 미구현이며 045 T010 PENDING/T016 금지를 유지한다. parent gate3 `f68c145`의 Rust1068/0/7·8단계 통과는045 증거이고 아래046 코드 검증을 대신하지 않는다. 실제 app 설치본 smoke/containment/restore 성공을 새 fixture로 주장하지 않는다.

## Targeted 실행

| 집합 | 실제 pass/fail/filtered | exit / 로그 |
|---|---|---|
| inventory/manifest/framing | 4+8+7 /0/0 | 0, `aw-046-foundation-final.log` |
| allocator 악성4case+escaped unknown key/enum+정상 exact-limit/state-last/10MiB streaming | 3/0/0 | 0, `aw-046-escaped-diagnostic-green.log` |
| schema JSON/SQLite fixture 및 OCR 수정 | 9/0/0 | 0, `aw-046-schema-ocr-green.log` |
| 원 native 모델 shape/default parity | 3/0/0 | 0, `aw-046-native-parity.log` |
| immutable payload ownership/hash/presence/quota binding | 3/0/0 | 0, `aw-046-binding-green.log` |

총37개는 위 targeted 집합의 합이다. logs는 `/private/tmp/` 아래 보존한다. 최초 internally-tagged Content heap 실패262423B >58478B exit101과 schema OCR red7pass/2fail exit101을 별도로 보존했다. thresholds/skip/기대값 완화로 통과시키지 않았다. native mirror supported case parity는 실제 filesystem canonical rewrite/repair나 restore 시험과 구분한다.

workspace strict Clippy(initial parser checkpoint) exit0, latest core+AW strict Clippy exit0. test-hooks 없이 core `--lib` default production check exit0. compile-red missing type 및 fixture creation FK787 실패는 실제 수행 실패로 보존했으며 성공 수량에 포함하지 않는다.

## 실제 heap 범위

parser: borrowed input 제외 `3*manifest_limit+8192`, decoder: retained manifest 포함 `4*manifest_limit+8192`. dense state-last125B/58478B, decoder16887B/75240B; escaped hash8317B/156848B, decoder57869B/206400B. 정상 manifest87B/16793B, 10MiB streaming decoder2954B/19660B. caller/sink/semantic-stage/SQLite native allocation 및 OS RSS는 포함하지 않는다. 모든 입력의 엄밀 상한/production latency로 표현하지 않는다. immutable owner의 payload retention 한도는 별도이며 binding 때 bytes를 복사하지 않는다.

## 전체8단계 gate / 남은 검증

순차 OCR→Codex 반영 뒤 exact `8bc9dddefab411ec999dc8698fcf8e674a69af86`/initial clean tree에서 `/private/tmp/aw-046-foundation-gate-1/run.sh`를 실행했다. CARGO_INCREMENTAL=0, script actual exit0/status8/8 exit0/complete이며 결과는 `summary.json`에 보존했다. fmt/clippy/workspace all-target Rust/check-types/pnpm test/build/workbench-client integration/AW integration은 각 실제 exit를 저장하고 실패 단계에서 종료한다. 이 partial checkpoint의 repository gate는 완료했지만 T030 전체 feature checkbox는 미완료다.

T008의 full reference/projection/owned SQLite image 및 실제 data-root/generation/fence/replay/installed restore는 미완료다. macOS prerequisite와 분리 가능한 fixture 작업을 계속하며 전체 목표를 complete/blocked로 축소 판정하지 않는다.

## 추가 오류 경로 red/green

긴 escaped unknown root key/source enum은 기존 typed derive 오류 생성에서 peak1048608B/1048612B > budget794660B/794681B로 실제 실패했다(`aw-046-escaped-diagnostic-memory.log`, exit101, executed1/filtered2). 공개 오류를 discard하는 것만으로 allocation 비용을 제거하지 못한다. non-retaining string preflight 반영 뒤 peak524395B/524398B로 감소했다. `aw-046-escaped-diagnostic-green.log`는 manifest8/archive7/allocator3 모두 pass/0fail/0filtered, exit0이며 원 late-state/duplicate/absent 및 정상10MiB 순서/예산을 보존했다. escaped hash 최신 peak8302B/156848B, decoder57854B/206400B; 이전 수치는 이전 checkpoint 증거로 유지한다.

### Gate1 actual counts / 실행·캐시 구분

Rust110 harnesses, 1105 pass/0 fail/7 ignored/0 measured/0 filtered. 신규 targeted37개도 이 전체 실행에 포함됐다. check-types13 successful 중12 cache/1 AW fresh; pnpm test12 successful 중11 cache/1 AW fresh(92 files/679 tests pass); build5 successful 중4 cache/1 AW fresh. client integration3 files/7 tests, AW integration3 files/14 tests는 실제 실행해 모두 통과했다. legacy cached 출력에 다른 worktree 경로가 포함된 것은 cache provenance이며 전체 frontend fresh 실행으로 주장하지 않는다. package/Cargo/pnpm lock 변경 없음. release bundle/실제 UI smoke/containment/restore 완료를 이 결과로 대체하지 않는다.
