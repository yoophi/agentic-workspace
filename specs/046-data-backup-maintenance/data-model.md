# 데이터 모델

## InventoryEntry

StoreId는 server Projects/SavedPrompts/Goals/AgentRunSettings/AcpSessions/OrchestrationSessions/Ledger, desktop Appearance/SessionWindows/WorkspaceLayouts의 폐쇄 enum이다. source path는 아래 inventory에서만 유도한다. owner, format/schema, writer admission class, present/absent, credential projection policy를 갖는다. wildcard source-root traversal은 하지 않는다.

| Owner | Relative path | 현재 write 경계 |
|---|---|---|
| server | projects.json / saved-prompts.json / goals.json / agent-run-settings.json | StorageCoordinator instance별 aggregate lock + intent ledger, recovery도 write |
| server | acp-sessions.json | store instance io_lock, runtime writer |
| server | orchestration-sessions.json | process normalized-path mutex, legacy recovery/hook/retry |
| server | workbench/ledger.sqlite | connection mutex/WAL, migrate/GC/intent/result/revision/publication/outbox ack |
| desktop | appearance-preferences.json | service mutex + native repository recovery |
| desktop | session-window-states.json | window move/resize/close native writes |
| desktop | worktree-workspace-layouts.json | 호출별 repository write |

lock/descriptor/token/log/cache는 payload가 아니라 runtime control domain이며 제외한다. generation pointer와 operation journal은 복원할 사용자 데이터가 아닌 현 runtime recovery metadata다.

## SnapshotEpoch and MaintenanceReservation

epoch ID, operation ID, server epoch, writer-generation, participant identity와 ack state, 각 store schema/revision/presence, ledger logical cursor를 갖는다. marker만 기록한다고 snapshot 성립하지 않는다. 모든 accepted writer가 fence 앞에서 끝나고 background/desktop 참가자의 durable generation-scoped ack가 확인돼야 Frozen이다.

상태: Serving → Reserving → Draining → Frozen → Snapshotting → Serving. restore는 Frozen 뒤 Staging → Validated → CommitDecided → Reopening → Serving이다. 모든 상태는 idle blocker이며 readonly status/cancel operation 경로는 유지한다. generation/participant replacement는 old ack를 무효로 한다.

## BackupManifest and ArchiveEntry

formatVersion, operation/snapshot identity, producer artifact/protocol/storage support, ordered store list, included/absent/projected disposition, payload bytes/SHA256, per-store schema/revision, typed omissions를 갖는다. runtime credential 값이나 arbitrary path를 manifest에 넣지 않는다. AgentRunSettings env projection은 omitted value locations와 별도 ReconfigurationRequired owner/agent scope를 archive 안의 private metadata로 기록하며 진단에는 노출하지 않는다.

ArchiveEntry는 store ID와 declared byte length, original/projection disposition, borrowed bounded chunks다. parser heap/entry/total quotas는 explicit validated limits다. checksum은 corruption 탐지이며 신뢰된 서명/authorization를 대신하지 않는다. 전체 EOF/hash/entry bijection 성공은 StructuralArchive만 발급한다. SemanticArchive는 별도 read-only schema/reference/projection validator의 성공을 요구하며, RestorableBackup은 신뢰된 snapshot provenance 및 actual gated restore admission을 추가로 요구한다. pure verifier는 epoch 정합성이나 production 복원 가능성을 증명하지 않는다.

## BackupOperation and RestoreGeneration

operationId/idempotencyKey/inputDigest/phase/result를 durable runtime journal에 보관한다. 같은 key/digest는 조회/replay, 다른 digest는 conflict다. `unknown`은 operation 조회로 해소한다. commit 뒤 취소는 rollback 완료와 구별하고 자동으로 NotApplied라 반환하지 않는다.

RestoreGeneration은 target schema, private staging identifier, validated manifest digest, previous/next generation, decision marker, reopen readiness를 갖는다. 활성 pointer는 유일한 authority이며 pointer publish 후 응답 유실은 재조회/replay로 applied를 판정한다. stale resolver는 CAS로 이미 commit된 winner를 rollback하지 못한다. archive bytes와 staged validated generation은 commit/reopen 전 immutable하다. 활성 generation은 Serving에서 정상 write되며 이전 snapshot과 구분한다. writer 재개는 reopen/cache rebuild/credential 재발급 및 별도 ReconfigurationRequired launch gate 활성화 뒤다.

ReconfigurationRequired는 generation/worktree/agent scope, typed omission, pending/resolved CAS를 갖는 credential-free policy record다. enabled-profile과 독립이며 모든 agent launch path가 resolution 전에 검사한다. ledger projected-result metadata는 source applied identity를 유지하되 원 full reply와 동일하다고 주장하지 않는 versioned replay policy를 요구한다.
