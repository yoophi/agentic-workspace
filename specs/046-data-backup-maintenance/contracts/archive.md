# Archive verifier 계약

## 독립 foundation admission

inventory enum/manifest validation/checksum/framing parser와 immutable fixture만 허용 후보다. production data root open, runtime assemble/bootstrap, schema migration/GC/reconcile, mutable ledger connection, live backup/create/restore entry는 없다. 순차 설계 리뷰가 이 경계를 판정한 뒤 tasks를 만든다.

## 형식 후보

magic+formatVersion+bounded manifest length+UTF-8 strict JSON manifest+ordered entries의 uncompressed stream이다. 각 entry는 closed StoreId와 u64 length+exact bytes다. 임의 filename/link/type entry는 없다. version/length/duplicate JSON field/unknown required field/overflow/quota/extra/truncated stream을 typed failure로 거절한다. EOF 뒤 trailing bytes도 오류다. zero optional file은 absent와 empty file을 구분한다.

source filesystem adapter는 future gated 경로다. root와 file handle의 실제 identity/ownership/regular-file/no-follow 확인을 통해 symlink replacement와 hardlink alias를 거절한다. 경로 문자열 검사만으로 race를 닫았다고 주장하지 않는다. macOS filesystem API feasibility/fault fixture는 implementation 전 prerequisite다.

manifest에는 inventory store 전체가 정확히 한 번 나타나며 included entry와 bijection이어야 한다. mandatory store/known optional disposition을 explicit schema rule로 결정한다. ledger payload는 SQLite read-only integrity/schema fixture validation; manifest version만 읽고 database migrate를 실행하지 않는다. JSON은 원래 domain schema와 reference invariant를 검사한다. directory/path/size/hash 검증만으로 domain semantics 통과를 주장하지 않는다.

기본 proposed limits: manifest1MiB, entry count32, store128MiB, total1GiB. ingress chunk64KiB, bounded incremental hash, parser allocation/retention 예산을 공개하고 allocator regression으로 검증한다. limits 변경도 nonzero/overflow-safe이어야 한다. oversized 자료는 quota error이며 일부 누락 성공/threshold 시험 완화로 처리하지 않는다.

## 민감 데이터

runtime control credential/descriptor/workbench/server/log/cache/raw events는 allowlist 밖이다. env 값은 gated typed projection에서 제외하고 manifest/private payload에 omission을 선언한다. 사용자가 기록한 prompt/document/settings는 private metadata이며 arbitrary secret scanner의 완전성을 주장하지 않는다. diagnostic은 stable code/store count/size만, 값·env key·path·prompt·payload를 싣지 않는다. 실제 archive permission0600/private directory0700과 profile reconfiguration은 production adapter task로 유지한다.

## 결과

InvalidVersion, InvalidManifest, UnsupportedSchema, DuplicateStore, MissingStore, UnexpectedEntry, InvalidEncoding, QuotaExceeded, ChecksumMismatch, IncompleteArchive, UnsafeSource, InvalidDomain, Cancelled, StorageUnavailable의 typed 실패 후보다. 실패 뒤 후속 byte 소비/성공 capability 발급은 금지한다. StructuralArchive는 framing/hash/bijection만 확인한다. SemanticArchive는 domain schema/reference와 declared credential projection까지 별도 검사한 결과다. RestorableBackup은 gated provenance/compatibility/maintenance admission을 확인한 결과로만 발급하며 StructuralArchive를 암시적으로 승격하지 않는다. 각 결과는 digest/disposition 및 검증 단계에 연결되고 검증 뒤 mutable source 교체가 이를 재사용하지 못하도록 동일 immutable bytes/handle identity에 연결한다.

## Store presence / schema policy

manifest는 10개 ID를 모두 갖는다. legacy/import source는 store 부재를 typed legacy disposition으로 선언하며 정상 초기화 의미(빈 목록/기본 appearance 등)는 per-store 원래 parser와 대조한다. Ledger 부재는 supported legacy import 후보이지 현재 v3 ledger로 가장할 수 없다. sourceFormat/targetSchema 판정 및 gated staging migration+검증 전 RestorableBackup이 아니다. current-generation snapshot은 현재 schema의 실제 ledger를 필수로 포함한다. JSON이 현재 raw list/record인 경우 manifest에 독립 version/revision을 기록하되 파일에 존재하지 않는 envelope/revision을 읽었다고 주장하지 않는다. 구체 per-store schema adapters와 missing defaults의 parity fixture는 tasks에서 구현하며 pure structural 결과와 분리한다.

## Ledger 반환값과 projection replay prerequisite

`handlers/agent_run_settings/mod.rs:94–98`은 saved settings DTO를 Applied output으로 반환하고 intent_first/SQLite complete는 이를 result_json에 보존한다. settings JSON env projection만으로 credential exclusion을 증명할 수 없다. archived ledger의 해당 result와 모든 발견된 credential-bearing typed projection도 같은 정책을 적용해야 한다. input_fingerprint는 원 normalized input digest이며 raw input 저장이라고 오해하지 않는다.

원본 DB는 수정하지 않는다. future export projection은 staged DB에서 operation kind/schema별로 알려진 result를 projection하고 identity/key/fingerprint/state/revision/outbox 관계를 유지한다. raw arbitrary result scan/secret-name heuristic은 금지한다. metadata에 projected source result와 omission을 선언하고 restore 이후 projected replay가 원본 full settings save와 동일 성공 payload로 가장하지 않도록 **versioned restored-result/public retry 계약**과 active ReconfigurationRequired를 함께 정의·검증해야 한다. 이 계약/호환성 구현 전 credential-bearing ledger를 export하는 production 기능은 reject/fail-closed다. projected applied result를 NotApplied로 바꾸거나 key를 제거해 side effect 재실행을 유도하지 않는다. source run/outbox/idempotency 의미를 유지하는 same-key/new-key/old client compatibility 회귀가 없으면 SemanticArchive/RestorableBackup으로 승격하지 않는다. 이것은 전체 목표 삭제가 아닌 production prerequisite task다.
