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


## T008 owned image / nested references 추가 검증

parent exact8bc9ddd gate1을 반복하지 않았다. 새 code에 대해 host target 정리 완료 뒤 `CARGO_INCREMENTAL=0 cargo test -p workbench-core`의8 명시 test target을 실행했다. `aw-046-owned-nested-targeted.log`/`.exit`: inventory4/manifest8/archive7/memory3/schema9/binding3/nested5/owned SQLite+JSON4 = **43 pass/0 fail/0 ignored/0 filtered, exit0**. 기존 native app parity3은 이전 코드 증거로 보존하며 이 core 재실행 수량에 더하지 않는다. 이번 새9개 시험과 기존 targeted37개의 서로 다른 시험 합집합은46개지만 전체 workspace fresh 실행 수량이 아니다.

owned SQLite tests는 v2/v3 closed image를 read-only SQLite-owned copy로 검사하고 report/digest를 원 byte owner 수명에 연결한다. 원 source image SHA/header가 성공/실패/반복 검사 후 바뀌지 않는다. corrupt/newer/skew/header 오류 및 hash-valid invalid JSON을 거절한다. cross-store run audit는 matched/different/unscoped/missing disposition을 보존하며 production quiesce·live WAL completeness·모든 reference/projection/replay 검증·SemanticArchive 승격을 주장하지 않는다.

새 구현 전 missing API compile-red101, 잘못된 초기 nested fixture shape101, 실제 nested contract red1pass/2fail101을 구분 보존했다. task handoff/과거 reporter run/Message opaque metadata 정상 순서는 보존한다. 사용자 target 정리 경계에서 기존 handle27298의 object copy ENOENT exit101은 환경 실행 실패이며 통과 수량/기능 회귀 근거에 포함하지 않는다. 새 Clippy/default check 및 순차 OCR→Codex는 실제 종료 뒤 기록한다. Cargo/pnpm lock 변경 없음.

T008 owned checkpoint strict Clippy `cargo clippy -p workbench-core --all-targets -- -D warnings` actual exit0(`aw-046-owned-clippy.log`/`.exit`), default production `cargo check -p workbench-core --lib` actual exit0(`aw-046-owned-default-check.log`/`.exit`)을 확인했다. test-hooks의 deserialize 기능은 production default에 추가하지 않았다.


### Scalar/reference 후속 code 변경

`aw-046-reference-dag-red.log`6pass/1fail exit101, `aw-046-sql-shape-red.log` nested7pass/schema9pass1fail exit101을 보존했다. 이후 affected4 harness의 `aw-046-shape-dag-green.log`/`.exit`는 nested7/schema10/owned4/binding3 =24pass/0fail/0ignored/0filtered exit0다. unchanged inventory/manifest/archive/memory22개는 직전43 targeted 성공과 코드 동일하므로 반복하지 않는다. 현재 core targeted의 최종 서로 다른 시험 coverage는46개이고 이전 native3까지 합집합49개이며 전체 workspace fresh 수량으로 표현하지 않는다. 기존 exact8bc9ddd8gate 및 각 source checkpoint를 보존한다. 이번 strict Clippy 결과와 순차 리뷰는 실제 종료 후 기록한다.

scalar/reference 최신 `cargo clippy -p workbench-core --all-targets -- -D warnings`도 actual exit0(`aw-046-shape-dag-clippy.log`/`.exit`)이다.


Codex C-S1 음수 contract revision 지적은 기존 선행 `<1` predicate와5경계 입력(-1,0,u32MAX+1 거절;1,u32MAX 허용)의 실제 complete-path 시험으로 오탐 판정했다. validator code 변경 없음. `aw-046-contract-bound-finding.log`/`.exit` schema11pass/0fail/0filtered exit0, fixture directory 불변. 새 시험까지 현재 독립 core coverage47개, 이전 native3 포함 합집합50개이며 전체 gate 수량으로 주장하지 않는다. 후속 순차 리뷰/Clippy는 실제 종료 결과를 따로 기록한다.


### Cohesive original graph/replay + lifecycle

`aw-046-graph-lifecycle-cohesive.log`/`.exit` affected4 harness35pass/0fail/0ignored/0filtered exit0. graph10/nested7/owned7/schema11 실제 실행이며 unchanged parser/frame/memory/inventory/binding25는 이전 코드 성공을 보존한다. 현재 서로 다른 core targeted coverage60개, 이전 native3 포함 합집합63개이고 전체 fresh workspace gate 수량이 아니다. graph fixture는 original domain service·in-memory repository 및 command service+fake no-process worker로 만들었으며 validator가 runtime/FS bootstrap을 호출하지 않는다. Starting/Active/Retained는 metadata class일 뿐 OS liveness·idle readiness가 아니며 pending/stale/legacy delivery는 그대로 보존한다. SemanticArchive/RestorableBackup 발급 없음.

initial wrong method compile101, original graph red1/3 exit101, oversized delegate fixture setup7/1 exit101 및 lifecycle API 부재 compile101을 별도로 보존했다. shared fixture module에는 시험 등록이 없어 원 서비스 setup 코드만 재사용한다. 이 cohesive source의 Clippy/순차 리뷰를 실제 종료 뒤 기록한다.

Cohesive source strict Clippy(`CARGO_INCREMENTAL=0 cargo clippy -p workbench-core --all-targets -- -D warnings`) actual exit0: `/private/tmp/aw-046-graph-lifecycle-clippy.log`/`.exit`. 검사 중 코드 변경·중복 실행 없이 동일 handle의 완료 결과를 수집했다.

C-G1 수정: `aw-046-reciprocal-green.log`/`.exit` affected4 harness37pass/0fail/0filtered exit0(graph11/owned8/nested7/schema11), strict Clippy actual0 `aw-046-reciprocal-clippy.log`/`.exit`. 원 서비스 재할당·양방향 current assignment·과거 metadata 불변을 각각 검증했다. core targeted 서로 다른62개/기존 native3 합집합65개이며 fresh 전체 gate 수량이 아니다. 원 Codex needs-attention Medium1과 red10/1 exit101도 보존한다. T008 partial7/31·production gate 변화 없음.

C-G2 최종 affected4 harness38pass/0fail/0filtered actual0(`aw-046-main-root-final.log`/`.exit`), strict Clippy0(`aw-046-main-root-clippy.log`/`.exit`). graph12/owned8/nested7/schema11; core targeted63/이전 native3 합집합66은 fresh 전체 gate 수량이 아니다. 원 Codex verdict와 source 조회 실패, child→Main red101을 별도 보존한다.

SQLite cohesive targeted6 harness48pass/0fail/0ignored/0filtered actual0: `/private/tmp/aw-046-ledger-contract-targeted.log`/`.exit`. 서로 다른 core targeted70/이전 native3 합집합73은 전체 fresh gate 수량이 아니다. original schema/winner/key evidence만 추가했으며 operation-specific result/projection/physical quiescence/admission은 미입증으로 유지한다. intermediate101 3건은 review-ledger에 원인별 보존한다.

SQLite cohesive strict Clippy actual0(`/private/tmp/aw-046-ledger-contract-clippy.log`/`.exit`)와 `cargo check -p workbench-core --lib --no-default-features` actual0(`/private/tmp/aw-046-ledger-contract-default-check.log`/`.exit`)를 확인했다. T008 partial과 test-hooks-only 경계를 유지한다.

C-L1 BLOB/NULL publication key 지적은 기존 선행 typeof predicate와 실제 complete-path 부정2/정상1 fixture로 오탐 판정했다. `/private/tmp/aw-046-publication-id-finding.log`/`.exit` ledgercontract8/0/0filtered actual0; validator 변경 없음. 기존48 affected 검증과 구분하며 core targeted71/이전 native3 합집합74는 fresh workspace gate 수량이 아니다. 원 Codex needs-attention 결과/coverage를 보존한다.


### T008 cohesive typed SQLite result/state + immutable settings evidence

원 Durable registry14종에 대해 원 output DTO(applied)·WorkbenchFault(failed) shape와 operation state/result/revision↔aggregate revision 관계를 검증했다. typed_result_rows는 shape evidence이고 모든 non-null result는 여전히 unvalidated_result_rows에 남는다. 삭제된 entity/worktree/profile을 참조하는 정상 과거 결과를 현재 존재 조건으로 거절하지 않는다. settings는 원 normalize_settings/effective_profiles의 legacy seed·global selection·삭제된 선택·duplicate/blank/unknown profile 및 all-builtins-disabled 원 invariant를 private clone 수량으로 남기며 archived bytes를 변경하지 않는다. external catalog/actual launch·credential projection/restored replay/admission은 미완료다. test-hooks-only·T008 partial7/31(잔여24)·045 T010/T016·production gate는 유지한다.

`aw-046-ledger-results-red.log`/`.exit` actual101:3개 모두 실패하여 old checker의 wrong typed DTO/fault/state 승인 경로를 재현했다. 반영 뒤 `aw-046-ledger-results-green.log`/`.exit`3harness22pass/0fail/0filtered actual0. `aw-046-settings-policy-red.log`/`.exit` actual101은 새 report API 미구현 compile 실패이며 기능 assertion red/통과로 세지 않는다.

최종 `/private/tmp/aw-046-results-settings-targeted.log`/`.exit`8harness57pass/0fail/0ignored/0filtered actual0: ledgercontract8/results3/nested7/graph12/owned8/binding3/schema11/settings5. strict all-target Clippy actual0(`aw-046-results-settings-clippy.log`/`.exit`), default `cargo check -p workbench-core --lib --no-default-features` actual0(`aw-046-results-settings-default-check.log`/`.exit`). core targeted 서로 다른79/기존 native3 합집합82는 fresh workspace gate 수량이 아니다. exact8bc9ddd 전체8gate 증거는 이전 코드로 보존하며 새 코드 전체 gate로 표현하지 않는다. 다음 OCR→Codex는 이 cohesive diff와 C-L1 오탐 회귀/원 verdict 보존을 함께 검토한다.


### Typed result/settings Codex --wait 결과

job `review-mumcrh7o-dbgaa4`, thread `01a0ec0e-969c-7241-b515-133cc0da1d3e`, base ded55d4/head a7955f2(source8d20924), `/private/tmp/aw-046-results-settings-codex-review.md`/`.exit` actual0. supplied diff 전체13/13(9 Rust/4 Markdown)와 supplied full source를 검토했다고 보고했다. literal source104457bytes/23sections를 실제 focus 인수에 제공했으며 full current validator(선행 <1/typeof 포함), helpers, 원 SQLite 전체 관련 함수, 원 settings normalizer/global selector, DTO/fault/static registry를 포함한다. `/private/tmp/aw-046-results-settings-codex-{source-context.md,source-manifest.json,focus.txt}`에 exact HEAD·범위/line/byte/SHA256을 보존했다. 첫 함수 추출 assertion은 job 실행 전 실패했고 공백 regex를 수정한 뒤 실행했다. reviewer의 독립 시험은 없었다.

원 verdict **needs-attention**, High1 C-R1을 보존한다. ‘Typed result checks do not establish safe archive or replay admission’은 **유효한 기존 미완료 prerequisite**이며 새 노출/validator 회귀는 아니다. reviewer도 typed result가 여전히 unvalidated_result_rows에 남고 SemanticArchive/RestorableBackup 발급이 없음을 명시했다. T008 semantic admission 및 gated T020/T022 credential projection/restored replay 과제에서 추적하며 production reconfiguration/restore gate를 유지한다. 구현한 output shape를 full admission으로 바꾸지 않는다. C-L1 오탐은 existing typeof guard로 reviewer가 확인했다. 새로운 fixture 코드 결함0/기존 미완료 prerequisite1/미판정0. 이전 needs-attention verdict를 approve로 덮어쓰지 않는다. 다음 독립 작업은 원 JSON nested/default/ignored legacy field disposition이며 전체045·046 완료/merge-ready는 아니다.


### T008 cohesive original JSON/ledger ignored-member disposition

원 reader의 무시되는 legacy member를9개 JSON 및 known output/fault에 직접 관측하는 private wrapper를 추가했다. Serde methods/access를 위임하고 IgnoredAny만 수량화하므로 unknown subtree는1회, dynamic map/opaque details는 original reader대로 보존한다. 원 serde(skip) binding·missing optional/default와 nested profile/role unknown field를 fixture에서 검증했고 unknown 내부 duplicate/depth quota·invalid enum/negative scalar는 계속 거절한다. secret field 이름/값은 report에 나오지 않는다. exhaustive future schema/flatten/Content/opaque policy나 full semantic admission으로 확대하지 않는다.

`aw-046-legacy-fields-red.log`/`.exit` actual101은 새 report API 미구현 compile 실패(기능 assertion 아님). `aw-046-legacy-fields-green.log`/`.exit`4pass/0fail/0filtered actual0, 공유 original producer helper의 unused warning은 사용처가 다른 target에 있는 method로 확인하고 해당 test module에만 allow(dead_code)를 명시했다(시험 skip/threshold 변경 없음). 최종 `/private/tmp/aw-046-legacy-disposition-targeted.log`/`.exit`9harness62pass/0fail/0ignored/0filtered actual0: contract8/results4/legacy4/nested7/graph12/owned8/binding3/schema11/settings5. 기존57 통과와 새로운5 회귀를 구분한다. typed rows에도 unvalidated 결과 수량을 유지한다. core targeted 서로 다른84/기존 native3 합집합87은 전체 fresh gate 수량이 아니다.7/31·T008 partial·045 T010/T016 및 T020/T022 실제 projection/replay/production gate는 유지한다.

Strict all-target Clippy actual0(`aw-046-legacy-disposition-clippy.log`/`.exit`) 및 default lib check actual0(`aw-046-legacy-disposition-default-check.log`/`.exit`). 체크 중 코드 변경·동일 시험 중복 실행 없이 동일 handle 결과를 수집했다. 이 cohesive 변경은 다음 순차 OCR→Codex로 검토한다.


### Ignored-member Codex --wait 결과

job `review-mumd35qs-g2i5ic`, thread `01a0ec16-e77d-7103-a80f-7f181fd3f993`, base9029b74/head0b4b3a1(sourcee6e0441), `/private/tmp/aw-046-legacy-disposition-codex-review.md`/`.exit` actual0. supplied diff11/11 및 complete current validator/wrapper/model/DTO/fault/registry를 검토했다고 보고했다. literal context116362bytes/19sections는 focus에 직접 제공했고 `/private/tmp/aw-046-legacy-disposition-codex-{source-context.md,source-manifest.json,focus.txt}`에 exact HEAD·제공 범위를 보존한다. 초기124347byte focus는 안전 인수 한도 assertion으로 job 실행 전에 중지했다. 변경되지 않은 SQLite transaction/settings policy(직전 리뷰에 전체 제공)는 이번 reader-observation diff의 직접 context에서 제외하고 모든 남은 함수/정의는 중간 truncate 없이 전체를 제공했다.

원 verdict **needs-attention**, High1은 기존 C-R1 credential projection/restored replay/capability admission prerequisite의 중복이다. reviewer는 이번 ignored-member 변경에 새 material defect가 없고 기존 gate이며 새 노출 경로가 아니라고 명시했다. 원 verdict를 승인으로 바꾸지 않으며 새 결함0/기존 prerequisite 중복1/미판정0으로 분리한다. T008 partial7/31 및045 T010/T016·T020/T022 실제 production gate를 유지한다. 같은 부분 구현 재리뷰를 추가 반복하지 않고 새 parser 경로의 전체 gate와 남은 fixture-only admission 정책을 이어간다.


### Same-code gate-2 disk failure / recovered gate-3

exact a44b371(clean sourcee6e0441)을 유지했다. `/private/tmp/aw-046-foundation-gate-2/status.txt` fmt0/clippy0/cargo-test101·FAILED 및 원 logs를 보존한다. cargo/linker archive creation의 No space left on device/errno28이며 시험 assertion 실패가 아니라 build-stage 환경 실패다. functional test 통과로 세지 않는다. actual handle53741 exit101을 수집했다.

ps의 cargo/rustc/clang/cc/ld/rust-lld 부재를 확인한 단일 executor가 현재 worktree target에 cargo clean(actual0)을 실행했다.9.4GiB/12029 files만 정리했고 git/source·다른 worktree/개인 파일은 건드리지 않았다. df372MiB→9.5GiB, `/private/tmp/aw-046-target-space-{recovery.json,clean.log,clean.exit}`에 기록했다. 이후 사용자가 별도044 worktree target38GB를 정리해 free44GB라고 보고한 조치는 분리 기록하며 현재 target/gate3를 건드리지 않았다.

CARGO_INCREMENTAL=0·CARGO_PROFILE_DEV_DEBUG=0·CARGO_PROFILE_TEST_DEBUG=0·CARGO_BUILD_JOBS=2로 debug symbol 산출물/컴파일 동시 부하를 줄였다. test 범위/threads/assertions/threshold/macOS 지원은 줄이지 않았다. 동일 source의 기존 fmt/strict workspace all-target Clippy0는 gate2 근거로 재사용하고 나머지6단계를 새 gate3로 실행했다. `/private/tmp/aw-046-foundation-gate-3/{head.txt,initial-status.txt,reuse.json,status.txt,summary.json,actual-script.exit}` exact HEAD/clean/actual handle57737exit0·complete. combined8단계 모두0, fresh6/reused2를 구분한다.

Rust117harness1155pass/0fail/7ignored/0filtered 실제 workspace all-target 실행. check-types13/test12/build5 tasks 모두 Turbo cached이며 기존 동일 frontend 입력의 검증이다. client integration3files7tests와 AW integration3files14tests는 직접 fresh 실행0이다. 이전 exact8bc9ddd gate 및 모든 실패를 보존한다. 이 결과도 부분 fixture foundation 검증이며 T008 partial7/31·045 macOS containment·전체046/서버 전환 완료나 merge-ready가 아니다. 다음은 승인된 read-only fixture 범위의 declared env policy↔same-owner payload 검증이며 actual projection/export/restore·T020/T022와 production gate를 유지한다.


### T008 cohesive same-owner declared env consistency

미검증 manifest projection grammar와 raw env payload를 동일 immutable owner에서 대조하는 selected fixture 검사다. original raw global/profile env entry는 blank key/empty value·disabled/unused profile까지 포함한다. current settings-save result의 같은 env surface도 확인하며 shape 통과만으로 env 제외를 주장하지 않는다. unknown/ignored result 및 opaque fault.details/publication result/outbox는 future typed policy 전 UnsupportedSchema다. absent store의 nonzero omission declaration은 InvalidProjection; present payload declaration의 실제 source omission 수량은 검증 불가로 명시한다. source emission/staged projection/export/restore/API 변경·SemanticArchive/RestorableBackup 발급 없음. T008 full fixture admission과 T020/T021/T022 실제 projection/reconfiguration/replay 책임은 별개로 미완료다.

`aw-046-declared-env-red.log`/`.exit` actual101은 새 API/error variant 부재 compile 실패이며 기능 assertion red/통과가 아니다. `aw-046-declared-env-green.log`/`.exit` initial4pass/0fail/0filtered actual0. title의 unknown contract와 raw/saved-result profile/blank-key를 실제 fixture로 보완하고 최종 `/private/tmp/aw-046-declared-env-targeted.log`/`.exit`10harness67pass/0fail/0ignored/0filtered actual0: declaration5/contract8/results4/legacy4/nested7/graph12/owned8/binding3/schema11/settings5. hashing 전 private fixture setup만 원 store/write를 사용했고 inspector는 원 SQLite/image/JSON/hash/key/state/revision을 변경하지 않는다. report/debug는 private 값/key/path를 출력하지 않는다. core targeted 서로 다른89/기존 native3 합집합92는 fresh 전체 gate 수량이 아니다. gate3 exacta44b371은 이전 source의 완료 증거로 유지하며 새 수정분의 전체 gate로 세지 않는다.7/31·T008 partial·045 production gate 유지, 같은 부분 코드 리뷰 반복 대신 이 실제 잔여의 cohesive OCR→Codex를 진행한다.

Declared env cohesive strict all-target Clippy actual0(`aw-046-declared-env-clippy.log`/`.exit`) 및 default lib check actual0(`aw-046-declared-env-default-check.log`/`.exit`). 환경 복구 이후 debug0/jobs2 설정을 유지했으며 동일 source의67 affected 검사를 기록 목적으로 다시 실행하지 않았다.


### Declared-env Codex --wait 결과

job `review-mumdxycq-4bpd03`, thread `01a0ec2c-d38a-72d2-9cd0-4032bf930088`, base590ccaf/head878bfe2(source48d7363), `/private/tmp/aw-046-declared-env-codex-review.md`/`.exit` actual0. 원 verdict **needs-attention**, new material findings0. 전체11개 supplied diff 검토 및 fixture-only 범위를 명시했고 기존 T020/T021/T022 production prerequisite를 새 findings로 재개하지 않았다. host67 affected·Clippy/check0는 host 증거이며 reviewer 시험은 없었다. 원 verdict를 approve로 바꾸거나 기존 prerequisite를 새 결함으로 세지 않는다. 같은 코드를 추가 재리뷰하지 않는다.

literal source116082bytes/20sections와 focus118174bytes를 직접 제공했다. full validator/owner/new helpers/manifest·StructuralArchive/ArchiveDecoder.finish, 관련 원 normalizer/domain/DTO/fault/publication port 및 complete registry lookup/constructor 함수를 포함한다. `/private/tmp/aw-046-declared-env-codex-{source-context.md,source-manifest.json,focus.txt}` exact HEAD·범위/line/bytes/SHA256을 보존한다. unchanged registry/SQLite transaction 전체는 이전 context의 범위를 명시했다. 초기 const ctor 이름/추출 assertion 및 과대 context 한도 assertion은 job 실행 전에 실패했고 관련 complete function/범위로 보완해 시작했다(중간 함수 truncate 없음). 실제 reviewer 요약은11개 diff 검토를 확인하나20section 각각의 coverage 수량은 별도 보고하지 않았으므로 제공20=실제20개 모두 읽음이라고 단정하지 않는다.

다음은 lifecycle/profile/legacy admission의 독립 잔여를 한 cohesive 변경으로 진행한다. 원 reader/service가 허용하는 shape·defaults·fallback/history를 근거로 보존/판정하고 OS liveness/catalog/reconfiguration·actual omission/public replay/provenance는 production prerequisite로 분리한다. T008의 전체 완료 조건은 줄이지 않으며7/31·T008 partial·045 containment 및 전체 scope 미완료를 유지한다.


## T008 selected admission cohesive checkpoint

원 reader 허용 shape와 후속 save/restore policy를 구분해 Rejected/CompatibilityRequired/Compatible 및 lifecycle disposition을 실행한다. 초기 blank directory 기대 오류101(원 선행 InvalidReferences 유지), targeted76/0exit0, 최종 admission10/0exit0(이전9 대체), native original schema parity3/0exit0. affected 합집합77/core+native80은 whole gate 아님. same-owner SHA/debug sentinel, disabled/duplicate/deleted/normalized selection, legacy command seed/default, ignored field/invalid enum/env mismatch, v1/v2/v3 private SQLite 및 retained/starting/active·matched/adopted ACP·pending/stale/legacy Accepted를 포함한다. 실제 process/catalog/display/projection/replay/capture proof 및 SemanticArchive/production restore는 실행하지 않았다. T008 partial7/31·045 gate 유지; declared-env 원 needs-attention/new material0 및 기존 prerequisites는 재분류하지 않는다.


### Admission Codex 신규 Medium: appearance canonical classification

job review-mumeovli-vkz8i6/thread01a0ec3f-febc-7691-89ae-185fa3cc6f22, base2af4fab/head4df40a0(source0b15958), `/private/tmp/aw-046-admission-codex-review.md`/`.exit` actual0. 원 verdict needs-attention, new material Medium1. reviewer는 diff11개 및 supplied source를 검토했다고 보고했다; literal113888bytes/17sections 제공 수량을 실제 전부 읽은 수량으로 단정하지 않는다. 기존 T020/T021/T022 prerequisites와 새 C-A1 결함을 분리한다.

C-A1 유효: 원 JsonAppearancePreferencesRepository::is_canonical은 parsed Value와 serde serialized AppearancePreferences를 비교한다. present `{}`→fontSizeStep0 default뿐 아니라 extra legacy member/범위 보정에서도 읽기가 canonical write를 수행한다. 기존 scalar-only adjustment는 `{}`를 정적 Compatible로 놓쳤다. generic display/external proof로 미루지 않고 동일 비교 규칙의 native_reader_adjustments와 실제 CompatibilityRequired를 구현했다. `/private/tmp/aw-046-appearance-red.log`/`.exit` actual101: 새 결정적 시험0pass/1fail/10filtered, absent font case0≠1로 재현. filtered 실행을 통과 근거로 세지 않는다.

회귀는 `{}`/canonical0/정상-2·2/범위12/extra nested legacy member를 비교하고 same-owner payload의 SHA/원 bytes/Value 불변을 검사한다. 원 native AppearancePreferences serde Value comparison도 parity fixture에 직접 연결한다. 나머지 정책 시험의 backdrop helper만 canonical0으로 바꿔 무관한 appearance normalization이 기대를 가리지 않게 했으며 실제 `{}` 핵심 조건은 새 시험과 원 parity에 남는다. 원 bytes rewrite/canonical writer/bootstrap/restore는 호출하지 않는다. bounded JSON preflight 뒤 semantic Value 비교를 추가했으며 기존 manifest/parser allocator budget을 semantic heap/RSS 보장으로 확대하지 않는다. C-A1 판정/수정·실제 결과와 후속 OCR→Codex를 기록하고 T008 partial7/31 및 모든 production gate를 유지한다.

Appearance 수정 검증: `/private/tmp/aw-046-appearance-targeted.log`/`.exit`6harness44pass/0fail/0ignored/0filtered actual0, 원 native parity3pass/0fail/0filtered actual0(`aw-046-appearance-native`), strict all-target Clippy0/default lib check0(`aw-046-appearance-{clippy,default-check}`). 원 C-A1 needs-attention/Medium1은 보존하며 구현·실행과 reviewer 재검증을 구분한다.


### C-A1 후속 Codex --wait

job review-mumew8gd-m0uggc/thread01a0ec45-3b46-7fa1-b738-e0bc5195e2ea, base4df40a0/headd5a23fe(sourceeeee80f), `/private/tmp/aw-046-appearance-codex-review.md`/`.exit` actual0. 원/현재 verdict needs-attention 보존, C-A1 fixed 확인/new material findings0. reviewer는 diff7개와 supplied original reader/policy source 재검토를 명시했다. literal114525bytes/17sections(focus116553bytes)는 직접 제공 범위이며 actual section 수량을 추측하지 않는다. host44/native3/Clippy/check0는 host 증거다. 새로운 구현 없는 document 기록만으로 같은 코드를 재리뷰/재시험하지 않는다. T008 partial7/31 및 full production prerequisites 때문에 ship/merge-ready 승인으로 변경하지 않는다. 다음 새 전체8gate는 최종 수정 source의 workspace/integration checkpoint이며 기존 gate3 exacta44b371 증거와 분리한다.


## Gate4 selected-admission/C-A1 checkpoint (전체 feature gate 아님)

`/private/tmp/aw-046-foundation-gate-4/{head.txt,initial-status.txt,run.sh,status.txt,summary.json,actual-script.exit}` exact5c64bc990b91300a06dd709846cc2736098f2ec2(sourceeeee80f), actual tool handle48658exit0.8단계 모두0/complete. 각 command 종료 뒤 exit를 항상 저장했고 실패 뒤 set-e로 기록을 건너뛰는 경로가 없다. tracked source는 실행 동안 고정됐으며 initial-status의 unrelated untracked docs/code-review-app-migration.md를 제외·보존했다.

Rust119harness1171pass/0fail/7ignored/0filtered 실제 workspace all-targets. check-types13success/12cache, pnpm test12success/11cache(AW92files679tests fresh), build5success/4cache; AW task만 fresh이며 나머지 cache evidence를 fresh로 가장하지 않는다. client integration3files7tests와 AW integration3files14tests는 직접 fresh 실제0이다. core targeted/원 native parity/후속 Codex C-A1 fixed/new material0와 연결하되 원 needs-attention/T020/T021/T022를 승인으로 바꾸지 않는다. 디버그0/jobs2 설정만 산출물 부담을 줄였고 test 범위·macOS 기준/threshold를 줄이지 않았다. gate2 errno28 및 prior gate3를 보존한다.

완료7/31·잔여24·T008 partial 유지, T029/T030의 full-feature final 및 T031 PR/merge-ready가 아니다.045 T010/T016 및 실제 capture/restore/배포/CLI/TUI/MCP/정리 요구를 우회하지 않는다. 같은 code의 추가 gate/리뷰는 반복하지 않는다.

다음 독립 실제 reader 조건: fs/orchestration_store::read_all은 schemaVersion을 current2로 바꾸고 legacy Accepted notification을 Pending+RuntimeLost로 변환한 clone을 반환한다. 현재 selected policy의 runtime delivery proof와 별개인 이 정적 original-reader 호환 조건을 원 snapshot fixture로 검증·판정한다. 원 bytes/key/report/dispatch/history는 그대로 보존하며 실제 전달·재시도/복구/production store를 호출하지 않는다. Project/Prompt/Goal/ACP 원 load는 typed 값을 반환하며 create/update normalization을 저장된 history의 read-time rewrite로 오인하지 않는다. full SemanticArchive/production projection/replay는 미완료다.
