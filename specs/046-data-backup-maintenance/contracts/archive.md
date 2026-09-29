# Archive verifier 계약

## 독립 foundation admission

inventory enum/manifest validation/checksum/framing parser와 immutable fixture만 허용 후보다. production data root open, runtime assemble/bootstrap, schema migration/GC/reconcile, mutable ledger connection, live backup/create/restore entry는 없다. 순차 설계 리뷰가 이 경계를 판정한 뒤 tasks를 만든다.

## 형식 후보

magic+formatVersion+bounded manifest length+UTF-8 strict JSON manifest+ordered entries의 uncompressed stream이다. 각 entry는 closed StoreId와 u64 length+exact bytes다. 임의 filename/link/type entry는 없다. version/length/duplicate JSON field/unknown required field/overflow/quota/extra/truncated stream을 typed failure로 거절한다. EOF 뒤 trailing bytes도 오류다. zero optional file은 absent와 empty file을 구분한다.

source filesystem adapter는 future gated 경로다. root와 file handle의 실제 identity/ownership/regular-file/no-follow 확인을 통해 symlink replacement와 hardlink alias를 거절한다. 경로 문자열 검사만으로 race를 닫았다고 주장하지 않는다. macOS filesystem API feasibility/fault fixture는 implementation 전 prerequisite다.

manifest에는 inventory store 전체가 정확히 한 번 나타나며 included entry와 bijection이어야 한다. mandatory store/known optional disposition을 explicit schema rule로 결정한다. ledger payload는 SQLite read-only integrity/schema fixture validation; manifest version만 읽고 database migrate를 실행하지 않는다. JSON은 원래 domain schema와 reference invariant를 검사한다. directory/path/size/hash 검증만으로 domain semantics 통과를 주장하지 않는다.

구현 기본 limits: manifest1MiB, closed store count10, store128MiB, total1GiB. ingress chunk64KiB, bounded incremental hash, parser allocation/retention 예산을 공개하고 allocator regression으로 검증한다. limits 변경도 nonzero/overflow-safe이어야 한다. oversized 자료는 quota error이며 일부 누락 성공/threshold 시험 완화로 처리하지 않는다.

## 민감 데이터

runtime control credential/descriptor/workbench/server/log/cache/raw events는 allowlist 밖이다. env 값은 gated typed projection에서 제외하고 manifest/private payload에 omission을 선언한다. 사용자가 기록한 prompt/document/settings는 private metadata이며 arbitrary secret scanner의 완전성을 주장하지 않는다. diagnostic은 stable code/store count/size만, 값·env key·path·prompt·payload를 싣지 않는다. 실제 archive permission0600/private directory0700과 profile reconfiguration은 production adapter task로 유지한다.

## 결과

InvalidVersion, InvalidManifest, UnsupportedSchema, DuplicateStore, MissingStore, UnexpectedEntry, InvalidEncoding, QuotaExceeded, ChecksumMismatch, IncompleteArchive, UnsafeSource, InvalidDomain, Cancelled, StorageUnavailable의 typed 실패 후보다. 실패 뒤 후속 byte 소비/성공 capability 발급은 금지한다. StructuralArchive는 framing/hash/bijection만 확인한다. SemanticArchive는 domain schema/reference와 declared credential projection까지 별도 검사한 결과다. RestorableBackup은 gated provenance/compatibility/maintenance admission을 확인한 결과로만 발급하며 StructuralArchive를 암시적으로 승격하지 않는다. 각 결과는 digest/disposition 및 검증 단계에 연결되고 검증 뒤 mutable source 교체가 이를 재사용하지 못하도록 동일 immutable bytes/handle identity에 연결한다.

## Store presence / schema policy

manifest는 10개 ID를 모두 갖는다. legacy/import source는 store 부재를 typed legacy disposition으로 선언하며 정상 초기화 의미(빈 목록/기본 appearance 등)는 per-store 원래 parser와 대조한다. Ledger 부재는 supported legacy import 후보이지 현재 v3 ledger로 가장할 수 없다. sourceFormat/targetSchema 판정 및 gated staging migration+검증 전 RestorableBackup이 아니다. current-generation snapshot은 현재 schema의 실제 ledger를 필수로 포함한다. JSON이 현재 raw list/record인 경우 manifest에 독립 version/revision을 기록하되 파일에 존재하지 않는 envelope/revision을 읽었다고 주장하지 않는다. 구체 per-store schema adapters와 missing defaults의 parity fixture는 tasks에서 구현하며 pure structural 결과와 분리한다.

## Ledger 반환값과 projection replay prerequisite

`handlers/agent_run_settings/mod.rs:94–98`은 saved settings DTO를 Applied output으로 반환하고 intent_first/SQLite complete는 이를 result_json에 보존한다. settings JSON env projection만으로 credential exclusion을 증명할 수 없다. archived ledger의 해당 result와 모든 발견된 credential-bearing typed projection도 같은 정책을 적용해야 한다. input_fingerprint는 원 normalized input digest이며 raw input 저장이라고 오해하지 않는다.

원본 DB는 수정하지 않는다. future export projection은 staged DB에서 operation kind/schema별로 알려진 result를 projection하고 identity/key/fingerprint/state/revision/outbox 관계를 유지한다. raw arbitrary result scan/secret-name heuristic은 금지한다. metadata에 projected source result와 omission을 선언하고 restore 이후 projected replay가 원본 full settings save와 동일 성공 payload로 가장하지 않도록 **versioned restored-result/public retry 계약**과 active ReconfigurationRequired를 함께 정의·검증해야 한다. 이 계약/호환성 구현 전 credential-bearing ledger를 export하는 production 기능은 reject/fail-closed다. projected applied result를 NotApplied로 바꾸거나 key를 제거해 side effect 재실행을 유도하지 않는다. source run/outbox/idempotency 의미를 유지하는 same-key/new-key/old client compatibility 회귀가 없으면 SemanticArchive/RestorableBackup으로 승격하지 않는다. 이것은 전체 목표 삭제가 아닌 production prerequisite task다.

## T001–T006 실제 framing/메모리 경계

format1은 8byte magic `AWBKP001`, little-endian u64 manifest byte length, 정확한 UTF-8 JSON manifest, present store별 canonical index u8 + little-endian u64 payload length + exact bytes다. absent는 entry가 없고 empty present는 header와 empty SHA256을 검사한다. manifest의 `format_version/source/producer/snapshot/stores`와 payload `state/bytes/sha256/schema`는 closed grammar다. unknown/duplicate member는 오류이며 absent payload는 state만 허용한다. present의 state-last 순서도 허용한다. hash는 lowercase hex64, JSON source schema0은 기존 파일에 version envelope가 있다는 뜻이 아니다. CurrentGeneration ledger는 present schema3, LegacyImport는 absent 또는 schema1–3을 선언할 수 있다. 선언 검증만으로 실제 SQLite schema를 증명하지 않는다.

parser heap 예산은 `3 * max_manifest_bytes + 8192`, decoder heap은 exact retained manifest를 추가해 `4 * max_manifest_bytes + 8192`다. overflow/nonzero limits와 ingress64KiB를 검사한다. parser는 fixed10 array/custom streaming payload visitor를 쓰며 internally-tagged Content/Value tree를 만들지 않는다. borrowed caller input/chunks, sink retention, downstream semantic validator 및 OS RSS는 이 예산 밖이며 production adapter가 별도로 합산해야 한다. allocator 시험은 악성 입력과 정상 exact-limit manifest/10MiB streaming을 측정한다. 모든 입력에 대한 수학적 allocator 상한이나 production responsiveness 입증으로 확대하지 않는다.

sink callback은 hash 완료 전 provisional bytes를 받으므로 실패 시 discard해야 한다. 이 pure 함수는 staging publish/restore를 하지 않는다. 실패는 sticky이고 이후 callback/success 발급을 금지한다. `finish()`는 exact complete EOF에서만 StructuralArchive를 발급한다. SemanticArchive/RestorableBackup 발급 경로는 아직 없으며 T007–T008 및 gated projection/provenance 과제를 유지한다.

## T007–T008 fixture 검사 진행 경계

`infrastructure::backup`은 test-hooks build에만 노출된다. `inspect_json_fixture`는 원 server domain Deserialize 타입과 native wire mirror에 대해 missing/empty 차이, appearance font normalization, duplicate/shape quota, record uniqueness와 selected orchestration in-store reference를 검사한다. source recovery/normalization rewrite는 하지 않는다. fixture workload 한도는 JSON1MiB/nodes8192/depth32/map members128/string256KiB이며 semantic heap/latency budget의 실제 측정 결과로 표현하지 않는다. native mirror의 전체 adapter parity, 모든 nested/cross-store 참조 및 unknown legacy field disposition은 full semantic admission의 남은 검증이다.

`inspect_ledger_fixture`는 caller-owned closed immutable DB의 selected column names, schema1–3 선언 일치, integrity 및 outbox parent/event identity를 읽기 전용으로 검사한다. DB16MiB/operation rows10000, cache2MiB는 fixture workload 제한이다. `immutable=1` 입력은 WAL/SHM/journal가 없어야 하며 path preflight는 production TOCTOU-safe identity open을 입증하지 않는다. source DB migrate/GC/reconcile 없이 close/reopen/no-file-write fixture를 실행한다. 모든 SQL column type/constraint·operation result/projection/replay 검증을 완료했다고 주장하지 않는다.

path/borrowed fixture report 자체는 StructuralArchive digest에 연결되지 않는다. 별도 `ImmutableFixturePayloads`의 `inspect_ledger`/`inspect_json_stores`는 동일 owner 수명에 bound report를 만들지만 credential projection은 검증하지 않는다. 따라서 이 단계에서 SemanticArchive/RestorableBackup을 발급하거나 report를 그러한 capability로 암시 전환하지 않는다. T008의 full semantic boundary·payload binding 및 T020/T022의 projection/replay prerequisite를 미완료로 유지한다.

### 추가 immutable payload/native parity 증거

`ImmutableFixturePayloads`는 StructuralArchive와 closed10 `[Option<Box<[u8]>>;10]`의 소유권을 받아 모든 presence/length/SHA256을 재검증한다. read-only slice만 돌려주며 source path/reopen/mutable borrowed bytes를 받지 않는다. caller가 구성하는 메모리와 retained payload 한도는 구분하고 nonzero max_retained_bytes·전체 byte quota를 검사한다. binding 자체는 payload를 복사하지 않는다. 이 타입도 schema/reference/credential projection을 완료했다는 SemanticArchive가 아니다. `inspect_ledger`는 이 owner의 ledger body에서 bounded read-only SQLite copy를 만들고 report의 수명과 archive digest를 owner에 묶는다. 원본 hashed image는 변경하지 않는다. SQLite deserialize가 WAL header를 직접 읽지 못하므로 비공개 copy의 header18/19만 rollback-mode로 정규화한다. 이것은 closed/checkpoint된 image의 logical inspection이며 live WAL 누락·quiesce·capture provenance를 입증하지 않는다. raw copy16MiB+cache2MiB는 workload 한도이고 native heap/RSS 측정 결과가 아니다. `rusqlite/serialize`는 test-hooks에서만 켜며 production snapshot/migrate/GC/recovery 경로는 없다.

`inspect_json_stores`는 같은 immutable owner의9 JSON body에 original schema/selected references를 검사한 뒤 ACP↔orchestration run 참조를 `(session, run)` 단위로 분류한다. matched workspace/different workspace/unscoped/missing ACP record는 read-only evidence다. prelaunch/retained history/manual adoption 때문에 없는 ACP record 또는 이전 workspace를 자동 삭제·복구하거나 domain corruption으로 일괄 거절하지 않는다. matched 수량도 process 생존·full semantic admission 증거가 아니다. lifecycle별 실제 admission/disposition 및 projection/replay를 완수하기 전 SemanticArchive를 발급하지 않는다.

nested task latest result/partial reports는 해당 task의 보고서여야 하며 latest는 result type이어야 한다. InputResponse는 같은 task의 inputRequest를 요구하되 Message의 기존 opaque inputReportId metadata는 보존한다. notification은 report의 task/type을 보존한다. task handoff 후 과거 notification generation과 현재 task generation이 달라도 허용하고 historical reporter run을 current node run과 강제로 같게 만들지 않는다.

AW app의 integration fixture는 실제 native AppearancePreferences/SessionWindowState/WorkspaceLayoutSettings를 읽어 mirror inspector와 shape/default/normalization 결과를 비교한다. 3개 시험은 i8 overflow/정상5step/범위 밖 normalization, flattened x/y/u32 범위와 필수 필드, optional width/map/null 및 알려진 legacy unused field를 포함한다. 실제 repository의 canonical rewrite/recovery·설치본 restore/세대 전환을 입증하는 시험은 아니다.

### 긴 오류 문자열의 heap amplification 방지

manifest byte limit 뒤 non-retaining streaming preflight를 수행한다. 현재 format1의 모든 유효 key는64bytes, 모든 유효 string value는128bytes 안이며 이 grammar 길이를 typed derive 전에 검사한다. preflight는 borrowed string/재귀 visitor만 사용하고 Value/Content/owned key를 만들지 않는다. 긴 escaped unknown key/source enum을 먼저 거절하여 derived 오류 formatter가 사적인 대형 문자열을 복사하기 전에 종료한다. 이후 원 strict typed parser가 duplicate/unknown/필수 필드와 per-field64/128/hex64 규칙을 검사한다. 두 pass는 bounded manifest 안에서 수행하며 production latency 측정을 대신하지 않는다.


### 추가 scalar/reference fixture 보완

SQL affinity/nullable PRIMARY KEY 선언만으로 row의 실제 scalar shape가 보장되지 않는다. fixture report는 schema version 정수형, ledger key/metadata text·contract u32 범위·revision 정수형, aggregate revision 비음수 정수형, stored result JSON 문법 및 applied/failed result 부재를 검사한다. publication state/result와 outbox payload JSON/scalar shape도 읽기 전용으로 확인하며 기존 NULL/orphan event identity는 InvalidReferences로 유지한다. operation kind/result payload의 typed 계약·DDL/index/constraint 전체 동일성·credential projection/replay를 검증했다는 뜻은 아니다.

parent task/dependency task 및 previous/successor generation 각각의 directed graph는 존재 검사 뒤 반복형 O(V+E) cycle 검사를 거친다. 두 generation 방향을 합치면 정상 previous↔successor도 cycle로 오인하므로 별개 graph로 검사한다. production 생성/수정은 없고 immutable fixture에만 적용하며 handoff 후 retained task/report/notification 정상 의미는 유지한다.


### 원 serialized graph/replay 및 lifecycle evidence

original OrchestrationService/CommandService가 만드는 graph를 private in-memory fixture로 캡처해 검증한다. validator는 이 서비스나 runtime/worker/FS bootstrap을 호출하지 않는다. generation main node는 실제 Main이어야 하며 report 수치·summary, session 내 report/command request namespace, dispatch ID/target node/request의 uniqueness와 message byte 정책을 원 생성/소비 계약과 맞춘다. bindMainRun/createChildTask/delegateGoal/setPresentation/dispatchPrompt/respondInput/cancelTask/retryTask의 result_ref는 각 원 소비가 다시 찾는 entity에 연결한다. handoff/reassignment 후 과거 node/generation/run은 삭제·현재 값으로 치환하지 않는다. request key의 empty 값·다른 operation/actor namespace도 원 API 허용을 유지한다. unknown replay kind는 immutable payload를 보존하며 unsupported_replay_records를 명시하고 완전한 semantic admission을 차단해야 한다.

File artifact는 원 validate_for_workspace의 relative/parent traversal lexical 규칙만 확인한다. 외부 Git 파일 존재·symlink/canonical containment는 probe하지 않으며 Text/Url의 원 opaque 의미를 보존한다. 외부 파일 복원이나 실제 참조 해결 성공으로 확대하지 않는다.

cross-store run은 `(session, run)` 별 Starting/Active/Retained metadata signal로 분류하며 동일 run의 여러 참조는 한 번 세고 node의 Starting signal을 active generation signal보다 우선한다. missing ACP는 이 세 lifecycle별로 구분한다. Active는 실제 process alive가 아니고 Retained는 process dead/idle 증거가 아니다. same/different/unscoped workspace와 missing record는 actual source/manual adoption/history 의미를 보존한다. pending command/notification, pure assert_current_binding이 실패하는 stale pending command, 과거 Accepted notification의 미확정 delivery를 별도 기록한다. 이 값들을 읽는 것만으로 취소/재시도/복구를 적용하거나 idle/SemanticArchive/RestorableBackup을 발급하지 않는다. 실제 admission은 quiesce·provenance·reconfiguration/projection/replay prerequisite까지 별도 만족해야 한다.

현재 child assignment는 task.assignedNodeId와 node.assignedTaskId가 양방향으로 일치해야 한다. 원 reassign_task가 이 관계를 함께 바꾸며 과거 report/dispatch/createChildTask replay 참조는 원 node/run을 유지한다. Main root task의 delegateGoal은 exclusive child slot을 쓰지 않는 원 계약을 유지한다. 정상 재할당은 실제 서비스로 생성하고, 한쪽 연결만 깨진 fixture는 InvalidReferences로 거절한다.

Main assignment 예외는 parent 없는 delegateGoal root이며 해당 retained task|generation|dispatch replay origin이 있어야 한다. Main 자체는 child exclusive assignedTaskId를 가지지 않는다. 원 reassign_task의 direct-child target 제약에 따라 일반 child task→Main은 거절한다. handoff 뒤 generation 변경은 과거 root origin을 삭제하지 않는다.


### T008 original SQLite layout / replay evidence

원 v1/v2/v3 정적 DDL은 test-hooks에서만 fixture template으로 제공한다. inspector는 별도의 빈 in-memory reference에 이를 실행해 sqlite_schema object/type/name/table/SQL token을 입력 DB와 대조한다. 입력 connection에는 read-only SELECT/PRAGMA만 실행하며 migrate/GC/reconcile을 호출하지 않는다. 원 table/column/PK/UNIQUE/CHECK/FK/delete policy 및 index/partial predicate를 확인한다. SQL token 비교는 quoted literal bytes를 보존하고 unquoted ASCII case/외부 whitespace만 다룬다. general SQL equivalence engine이 아니므로 알 수 없는 동등 표현이나 추가 object도 UnsupportedSchema로 보수적으로 거절하며 호환 migration을 임의 수행하지 않는다. object64/SQL64KiB는 workload quota이며 native/semantic heap·latency 측정 결과가 아니다.

publication published는 result와 정확히1 retained outbox가 함께 있어야 하며 pending/withdrawn에는 result/outbox가 없어야 한다. delivered_at이 있는 event도 replay를 위해 남으므로 거절·삭제하지 않는다. query는 compatible unique index를 확인한 뒤 winner 관계를 검사한다. 정상 원 publication publish/replay/ack/close-reopen과 v1/v2 예약 predicate를 보존한다.

ledger key/request는 원 Unicode character1–128 계약을 검사한다. principal/operation/revision 및 Durable scope는 원 registry로 읽되 unknown/newer/non-durable row는 payload/key/state/fingerprint를 그대로 유지하고 unsupported_contract_rows로 명시한다. 알려진 current Durable14종의 non-null result는 원 output DTO(applied) 또는 WorkbenchFault(failed)의 Deserialize shape를 검사하며 typed_result_rows로 기록한다. 모든 non-null result는 typed shape 통과 여부와 무관하게 credential projection/restored replay admission이 미완료이므로 unvalidated_result_rows에도 남는다. unknown 계약은 보존하며 typed 성공으로 가장하지 않는다. pending/unknown에는 result/revision이 없고 failed에는 revision이 없으며 applied revision>=1은 같은 aggregate의 현재 revision 이하인지 확인한다. 과거 결과의 삭제된 project/prompt/worktree/profile ID를 현재 store 존재 조건으로 바꿔 거절하지 않는다. 이 수량은 same-owner bound report에도 노출하지만 SemanticArchive/RestorableBackup/admission capability를 발급하지 않는다. credential projection/restored replay 및 완전한 JSON legacy/profile admission은 T008/T020/T022 잔여로 유지한다.


### Original result shape / immutable settings policy evidence

known result에 기존 bounded JSON preflight(1MiB/nodes8192/depth32/member128/string256KiB, duplicate rejection)를 적용한 뒤 원 DTO를 읽는다. EmptyOutput은 원 serializer의 null이며 삭제/Git worktree operation에 적용한다. fault.details와 DTO의 원 reader가 허용한 unknown fields는 full typed credential policy를 입증하지 않는다. report는 값·env key·payload를 진단에 싣지 않으며 result bytes/key/fingerprint/state/revision을 수정하지 않는다. workload quota를 native heap/RSS/latency 측정 근거로 확대하지 않는다.

SettingsFixtureAudit은 원 normalize_settings/effective_profiles를 private clone에만 적용해 변경/원 invariant 거절/legacy built-in seed/중복·빈 profile ID/unknown agent type을 수량으로 기록한다. selected profile은 원 app-global APP_COMMAND_OVERRIDE_SETTINGS_KEY 목록과 대조하며 local override를 launch selector로 가장하지 않는다. missing_selected_profiles는 목록 부재 증거일 뿐 external catalog 조회나 실제 launch 실패 판정이 아니다. 삭제된 선택을 default로 치환하거나 모든 built-in을 disable해 재설정을 대신하지 않는다. archive bytes는 그대로 보존하고 live save/restore/launch gate와 ReconfigurationRequired CAS는 production prerequisite 뒤 검증한다.


### Original-reader ignored legacy member disposition

private fixture_deserialization은 원 Serde Deserializer/Visitor/Seed/Access/Variant 호출을 그대로 위임하고 deserialize_ignored_any에서만 수량을 증가시킨다. unknown member 하나의 무시된 subtree는1회이며 이름·값·경로는 report에 보존하지 않는다.9개 JSON store와 known current Durable output/fault에 적용한다. nested typed field는 원 reader shape로 검사하고 dynamic env/command/panel-width map 및 원 fault.details Value는 임의 unknown field로 분류하지 않는다. 이는 원 reader가 실제 버린 값의 관측이며 flatten/internally-tagged Content buffer/opaque Value/미래 model을 포함한 exhaustive unknown-schema 증명이 아니다. unknown operation/contract는 별도 unsupported/unvalidated 수량을 유지한다.

preflight duplicate/node/depth/member/string/byte quota는 무시된 subtree 내부에도 먼저 적용한다. original optional/default/serde(skip) legacy는 삭제/원본 정규화 없이 읽으며 nonzero ignored 수량은 full compatibility/admission policy가 필요함을 나타낸다.0도 완전한 credential/projection/provenance 보장이 아니다. SemanticArchive/RestorableBackup 발급 없음, fixture-only T008 partial과 T020/T022 production prerequisite·045 gate 변화 없음.


### Same-owner declared env exclusion 검사 (fixture-only)

inspect_declared_env_exclusion은 같은 ImmutableFixturePayloads의 JSON/ledger full selected 검사 뒤 알려진 raw env map entry가0인지 확인한다. blank key·empty value·미선택/disabled profile도 raw entry로 센다. 원 normalization으로 숨기지 않는다. settings 및 current AgentRunSettingsSave output에 env가 남으면 InvalidProjection, settings/known-result ignored member·unknown contract·opaque WorkbenchFault.details/publication result/outbox surface가 있으면 UnsupportedSchema다. absent settings/ledger의 nonzero omission declaration도 InvalidProjection이다. staged export/projection/원 파일 rewrite는 없으며 result/key/fingerprint/state/revision/outbox를 보존한다.

BoundDeclaredEnvFixtureReport는 owner 수명/digest에 묶인 **known env map과 manifest 선언의 부분 일치 evidence**다. 실제 source omitted_values 수량·per-profile omission scope·ReconfigurationRequired CAS·versioned restored-result/public retry·provenance는 검증하지 않는다. 이미 projected된 payload만으로 원 omission 수량은 증명할 수 없으므로 present payload의 선언값을 getter로 읽을 뿐 검증했다고 하지 않는다.0/Ok 역시 SemanticArchive/RestorableBackup이 아니며 arbitrary user text/opaque/future schema의 완전 secret scanner가 아니다. 모든 non-null ledger result는 여전히 unvalidated_result_rows에 남는다. fixture-only full admission과 T020/T021/T022 실제 생산 경로의 책임을 분리하고 gate를 유지한다.


### Selected lifecycle/profile/legacy independent fixture decision

same-owner `assess_admission_requirements`는 원 schema/reference 검사 뒤 선택한 정적 admission 조건의 실제 Compatible/CompatibilityRequired/Rejected와 closed reason을 반환한다. original settings save invariant 실패·declared raw env 불일치는 Rejected, unknown replay/ledger 계약 및 projection-sensitive opaque ledger surface는 Rejected로 fail-closed다. ignored/normalization/profile ambiguity와 older/absent ledger는 CompatibilityRequired다. Compatible은 이 조건만의 결과이며 SemanticArchive/restore/launch 승인이 아니다. absent JSON defaults/known legacy seed·retained history는 reader 호환으로 보존한다. native original-reader normalization은 explicit compatibility이며 display fit/정규화 쓰기를 수행하지 않는다.

lifecycle는 NoReferencedRuns/RetainedHistoryCompatible/RuntimeProofRequired/DeliveryReconciliationRequired로 판정한다. missing/old workspace ACP를 일괄 corruption으로 거절하지 않고 Starting/Active/pending delivery는 실제 proof 없이 해결하지 않는다. 각 requirement의 requires_external_proof와 고정 production prerequisites를 별도로 반환한다. 한 report의 Compatible/빈 requirements가 all-writer/containment/provenance/credential projection/ReconfigurationRequired CAS/versioned restored replay proof를 대신하지 않는다. private owner 수명/digest에 bound하고 원 store/key/result/history를 변경하지 않는다. full original domain admission 및 SemanticArchive boundary는 T008 partial로 유지한다.


present Appearance는 원 reader is_canonical의 parsed Value↔serialized normalized prefs 비교 규칙으로 native normalization compatibility를 정적으로 판정한다. `{}`/범위 밖 font/추가 legacy member는 CompatibilityRequired이며 canonical `{"fontSizeStep":0}`는 이 항목0이다. 부재 파일의 default 의미와 present default 누락을 구분하고 bytes를 쓰지 않는다. display proof로 이 결정적 조건을 미루지 않는다. semantic Value allocation은 workload preflight 뒤 수행하며 측정하지 않은 semantic-stage heap 보장을 주장하지 않는다.


### 원 reader 정책의 유한 inventory / 정적 미구현 보완

[reader-policy-inventory.md](../reader-policy-inventory.md)에10 store별 실제 reader/service 함수와 원 정규화·역사 read 의미, replay/opaque 닫힌 판정 및 회귀를 고정한다. Orchestration read_all의 legacy schemaVersion과 Accepted notification clone 변환은 explicit static compatibility다. Accepted는 delivery external proof도 유지한다. Project/Prompt/Goal의 contemporary create/update normalization은 raw historical load에 적용하지 않고 ACP의 legacy timestamp/lossy command를 current launch validity와 혼동하지 않는다. unknown JSON replay/ledger 계약 및 projection-sensitive opaque ledger Value는 원 bytes/key/result/state를 보존한 채 Rejected다. known typed metadata와 모든 nonnull result의 restored replay 미입증은 별도 유지하며 full semantic factory는 없다.
