# Data Model: 서버 자식 프로세스 감독

> 현재 적용 범위 (2026-09-29): macOS-only. Linux/Windows 기술·증거는 후속 참고이며 이번 필수 완료/gate 대상이 아니다. macOS 보장 수준과 공통 데이터/출력/생명주기 계약은 유지한다.

## ProcessOwner

- `kind`: `Run | Terminal | Git | WatcherHelper | CatalogHelper | ShellProbe | Server`
- `owner_id`: domain이 발급한 stable ID
- `attempt_id`: owner 아래 실행 시도를 구분하는 UUID
- `created_at`

규칙:
- durable business owner는 spawn 전에 domain state에 예약된다. read-only helper owner의 domain 의미는 authenticated request/server 수명 안에서 transient다.
- domain reservation과 별개로 모든 ServerOwned child는 spawn 전에 durable containment recovery anchor를 가진다.
- 같은 owner의 새 attempt는 이전 attempt의 late stop/exit/output을 받지 않는다.

## ProcessSpec

- `program`: 실행 파일 경로/이름
- `args`: 분리된 argv
- `cwd`: server-host 절대 경로
- `env`: 값은 secret 취급하는 key/value 목록
- `owner`: `ProcessOwner`
- `purpose`: 고정된 진단 label
- `stdin_policy`
- `stdout_policy`, `stderr_policy`
- `timeout_policy`
- `termination_policy`

검증:
- shell command 문자열을 받지 않는다.
- 빈 program, 상대 cwd escape, 중복 env key, 0 또는 상한 밖 timeout을 거절한다.
- Debug/Display는 env value를 출력하지 않는다.

## SupervisedProcess

- `process_id`: supervisor 내부 UUID
- `owner`
- `state`
- `platform_identity`: macOS의 T010 검증된 observer/keeper/root audit identity와 recovery anchor(선택 API는 미확정). nonce/PID 단독은 충분하지 않으며 Windows Job identity는 후속 참고
- `descendant_identities`: macOS 검증된 observer가 env와 무관하게 유지·안전하게 재획득하는 live/terminated descendant identity 집합. event gap은 quarantine이고 nonce inventory만으로 0 판정하지 않는다
- `started_at`, `published_at`, `exited_at`, `reaped_at`
- `exit_reason`
- `stdout_state`, `stderr_state`

상태 전이:

```mermaid
stateDiagram-v2
    [*] --> Reserved
    Reserved --> Spawning
    Spawning --> Adopted: containment owns child
    Spawning --> Failed: spawn/adopt failure
    Adopted --> Published: publication CAS wins
    Adopted --> Active: transient activation CAS wins
    Adopted --> Aborting: cleanup CAS wins
    Aborting --> Stopping: cleanup owns tree
    Published --> Stopping: cancel/timeout/shutdown
    Active --> Stopping: complete/cancel/timeout/shutdown
    Published --> Exited: natural exit
    Active --> Exited: natural exit
    Stopping --> Exited: graceful or forced exit
    Exited --> Reaped: direct child or keeper waited
    Failed --> Reaped: partial child cleaned
    Reaped --> [*]
```

불변식:
- `published_at`은 containment adoption보다 빠를 수 없다.
- terminal outcome은 한 번만 정해진다.
- Reaped 전 registry entry를 제거하지 않는다.
- Unix cleanup은 process group과 descendant identity 집합이 모두 0으로 수렴하기 전 Reaped가 아니다.

## ProcessPublicationRecord (SQLite schema v3)

- `attempt_id` primary key
- `state`: `pending | published | withdrawn`
- optional `result_json`
- `created_at`, `updated_at`

규칙:
- 이 행은 platform-neutral publication 예약과 winner/result만 나타내며 child spawn, adopt, containment identity를 뜻하지 않는다.
- `Pending → Published|Withdrawn`은 조건부 갱신이며 최초 성공 전이만 승자다.
- `Published` 전이는 result와 outbox를 같은 transaction에 기록한다. 동일 result/event/payload 재시도는 replay하고 다른 payload는 거절한다.
- v2 ledger 파일을 v3로 올릴 때 기존 operation row와 contract/schema handshake를 보존한다.

## ProcessAttemptRecord (T016 이후 additive containment anchor schema)

- `attempt_id` primary key
- `owner_kind`, `owner_id`, optional `parent_owner_id`
- optional `operation_execution_id`
- `lifecycle_state`: `reserved | spawning | adopted | published | active | aborting | terminal`
- `domain_mode`: `durable_publication | transient_execution`
- `platform_kind`
- non-secret `containment_nonce`
- leader/keeper start identity metadata
- `created_at`, `updated_at`, optional `terminal_reason`

규칙:
- 모든 ServerOwned child가 spawn 전에 durable row를 만든다. 이 row는 crash containment용이며 transient helper를 durable business command로 바꾸지 않는다.
- env/argv payload, credential, protocol content는 저장하지 않는다.
- `Adopted → Published|Active|Aborting`은 동일 행을 조건부 갱신하는 단일 CAS다. 최초 성공 전이만 승자다.
- Published commit이 caller ack보다 정본이다. ack 유실 시 resolver가 v3 publication winner와 outbox를 읽는다.
- startup recovery는 unfinished row를 읽고 platform identity를 재검증한다.
- Reaped 뒤 anchor는 terminal tombstone/진단 보존 기간 후 GC한다.

## ProcessPublicationOutbox (SQLite schema v3)

- `event_id`: attempt와 공개 종류에서 결정되는 primary key
- `attempt_id`: `ProcessPublicationRecord` foreign key이자 v3에서는 unique. 현재 계약은 attempt마다 accepted/started 중 하나의 logical publication을 만든다.
- `event_kind`: `accepted | started`
- `payload_json`: 비밀값이 없는 idempotent projection
- `created_at`, optional `delivered_at`

규칙:
- durable domain result, `ProcessPublicationRecord=Published`, outbox insert는 하나의 transaction이다. T016에서 containment anchor를 추가한 뒤에는 publication winner와 anchor lifecycle의 원자적 연결을 별도 migration/transaction 계약으로 확장한다.
- unique event id로 logical publication을 한 번만 만든다. dispatcher 재전송과 reconnect replay는 허용하지만 projection은 중복 적용하지 않는다.
- `Aborting` winner에는 outbox가 없고, 이미 Published인 행에 cleanup CAS를 적용할 수 없다.
- 현재 foundation 시험의 메모리 projection은 한 live instance의 중복 억제만 증명한다. 실제 WS reconnect와 client process restart 뒤 중복 억제는 T020에서 durable cursor/projection 경계에 연결해 검증한다.
- WS `stream_sequence`는 v3 publication transaction의 필드가 아니다. T020 dispatcher가 durable event id를 기존 event hub sequence/replay에 연결한다.

## TransientAttempt

- read-only Git/watcher/catalog/PATH helper의 business 의미와 result는 in-memory owner/attempt다.
- spawn 전에 registry와 durable containment anchor를 예약하고 Reaped 뒤 registry를 제거한다.
- server crash 뒤 helper operation/result를 재개하지 않는다. anchor는 escaped descendant cleanup에만 쓰며 새 호출은 새 attempt를 만든다.

## StreamPolicy

### ProtocolFrames

- `framing`: v1은 newline-delimited
- `max_frame_bytes`
- `ingress_capacity`
- `frame_progress_deadline`, `min_progress_bytes_per_interval`
- owner `runtime_deadline`
- overflow/malformed/EOF outcome: typed fatal failure

frame 일부를 성공 데이터로 전달하지 않는다.

### ParsedCapture

- `max_bytes`
- `utf8_policy`: consumer가 선택하되 overflow는 typed failure
- complete output만 성공 결과로 반환한다.

### DisplayLog

- `max_retained_bytes`
- `max_event_bytes`
- `events_per_interval`
- `dropped_bytes`, `dropped_events`, `truncated`

### Null

- pipe를 만들지 않거나 즉시 폐기한다.

## ExitReason

- `Completed(status)`
- `SpawnFailed(kind)`
- `AdoptFailed(kind)`
- `Cancelled`
- `TimedOut`
- `ProtocolFrameTooLarge { limit, observed_at_least }`
- `ProtocolMalformed`
- `ProtocolUnexpectedEof`
- `ProtocolProgressTimeout`
- `CaptureOverflow { stream, limit }`
- `GracefulTimeout`
- `ForceKilled`
- `ServerShutdown`
- `ParentLost` (keeper가 server control EOF를 관측)
- `PlatformFailure(kind)`

## ProcessInventoryEntry

- `source_pattern`
- `category`: `ServerOwned | DaemonBootstrap | DesktopNative | Build | Fixture | OtherApp`
- `owner_kind`
- `stream_contract`
- `supervised`: bool
- `rationale`
- `validation_target`

`ServerOwned`는 `supervised=true`여야 한다. 나머지는 별도 owner와 제외 근거가 필수다.

### macOS recovery schema 채택 전 미해결 요구 (C1)

위 T016 record는 초안이며 nonce와 leader/keeper metadata만으로 escaped descendant를 복구할 수 없다. 승인될 schema에는 최소 root/observer epoch, 재사용 안전 root/descendant identity, parent-child lineage, birth/exec/exit sequence와 durable journal cursor, gap/quarantine 상태, cleanup owner epoch가 필요하다. env/credential은 저장하지 않는다. 이 필드를 나열하거나 알려진 identity만 journal하는 것으로 전체 tree 보장이 성립하지 않는다.

특히 event가 durable commit되기 전 observer/server/keeper가 함께 죽거나 observer 부재 중 root가 새 descendant를 만들면 journal 자체도 불완전할 수 있다. T007/T010은 birth 이전 실행 제한 또는 동등한 OS ownership 경계와 gap 뒤 complete-set 재구성 수단을 실제 입증해야 한다. 안전한 수단이 없으면 ES 후보는 탈락하며 nonce/group fallback이나 부분 live-set 0으로 성공 처리하지 않는다. actual 증거와 별도 schema 검토 전 T016 migration/retention 설계를 승인하지 않는다.
