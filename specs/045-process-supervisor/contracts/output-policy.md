# Contract: Child stream policy

> 현재 적용 범위 (2026-09-29): macOS-only. Linux/Windows 기술·증거는 후속 참고이며 이번 필수 완료/gate 대상이 아니다. macOS 보장 수준과 공통 데이터/출력/생명주기 계약은 유지한다.

## Protocol stream

- ACP stdout처럼 의미 있는 frame을 운반하는 stream이다.
- frame 최대 크기까지 exact bytes를 전달한다.
- 최대 크기 + 1 byte, malformed frame, frame 중간 EOF는 typed fatal failure다.
- 일부 bytes를 truncate/drop한 뒤 다음 frame을 정상 처리하지 않는다.
- fatal failure가 정해지면 stderr drain과 process tree cleanup은 끝까지 수행한다.
- bounded ingress가 가득 차면 protocol reader는 backpressure를 적용하되 status/cancel/shutdown control task를 막지 않는다.
- `frame_progress_deadline`과 `min_progress_bytes_per_interval`을 둔다. newline 없이 deadline을 넘기거나 최소 진행률 아래인 frame은 `ProtocolProgressTimeout` typed fatal failure로 tree를 종료한다.
- 전체 turn/runtime deadline은 domain timeout policy가 소유한다. 끝없는 정상 frame도 owner timeout/cancel을 우회하지 못한다.

## Parsed capture

- Git/curl/PATH probe처럼 완료된 stdout/stderr를 parser가 소비한다.
- 한도 안의 complete output만 성공이다.
- overflow, timeout, invalid required encoding은 typed failure이며 partial success가 아니다.

## Display log

- terminal output와 ACP stderr처럼 사용자/운영자에게 보여 주는 stream이다.
- byte/event/rate 한도를 넘는 부분은 정책대로 drop/truncate할 수 있다.
- `truncated`, dropped byte/event counters와 한 번의 marker를 제공한다.
- 줄바꿈 없는 입력도 event-byte 상한으로 잘라 drain을 계속한다.
- invalid UTF-8은 replacement 또는 bytes metadata로 표시하며 무제한 재시도를 하지 않는다.

## 동시성

- stdout/stderr는 별도 drain task/channel을 가진다.
- 한 stream의 느린 consumer가 다른 stream, wait, cancel을 막지 않는다.
- wait는 두 drain의 종료 또는 명시적 abort 결과를 합쳐 최종 outcome을 만든다.

## 회귀 matrix

| Case | Expected |
|---|---|
| protocol limit exactly | frame delivered |
| protocol limit + 1 | typed failure, tree terminated, next frame not delivered |
| malformed JSON-RPC | typed failure, pending request failed |
| mid-frame EOF | typed failure |
| incomplete frame slow-loris | progress timeout, tree terminated |
| endless valid frames | owner timeout/cancel remains responsive |
| stderr 100 MiB no newline | bounded log, cancel responsive |
| stdout+stderr pressure | no deadlock, both counters correct |
| capture overflow | no partial parsed success |
| secret sentinel | absent from diagnostics |

## 독립 foundation의 증명 경계

T036/T038/T039는 in-memory byte/chunk 입력, 주입 monotonic clock과 control 신호만 소비한다. OS process 생성/adopt, registry, ACP transport, durable ownership이나 종료 API를 참조하지 않는다. 이 layer는 frame 무손상·bounded retained bytes·fatal 뒤 후속 frame 금지·deadline 판정을 검증하지만 실제 stdout/stderr drain, backpressure 중 control scheduling, pending ACP request 실패, tree terminate/wait/reap를 증명하지 않는다. 그 연결과 100 MiB/2초 실제 요구는 T037/T040/T041/T055에 유지하며 T010 prerequisite 뒤 실행한다. 따라서 foundation 통과만으로 FR-016/FR-017이나 US3 성공을 표시하지 않는다.

## Pure layer 세부 예산과 의미

- `ProtocolFrames`의 frame byte limit는 newline delimiter를 제외한다. callback은 원 bytes를 빌려 받고 중간 frame list를 누적하지 않는다. 입력 chunk는 64 KiB 이하다.
- frame buffer는 fallible exact reserve다. payload `Value` tree 대신 모든 nested key/value와 문자열을 검사하는 streaming visitor를 사용한다. 파서 scratch와 frame을 포함한 명시 heap 예산은 `3 * max_frame_bytes + 8192`이며 `validation_budget_bytes()`로 노출한다. call stack은 serde_json 기본 nesting limit(128)로 별도 제한한다. dense JSON peak allocation 시험으로 buffer capacity만의 시험과 구분한다. 이 예산을 server 전역 budget에 연결하는 작업은 T041에 남는다.
- duplicate `jsonrpc/method/id/params/result/error`와 error `code/message`는 fatal이다. domain payload의 의미 검증은 T037/T040 ACP adapter에 남으며 원 payload를 진단에 싣지 않는다.
- display event는 newline 또는 event-byte 상한에서 끝난다. read chunk 사이 pending bytes를 보존하고 EOF `finish()`에서 마지막 event를 flush한다. pending 한도는 `event_bytes`, retained payload 한도는 `retained_bytes`, metadata 한도는 `retained_events`다. 전역 예산에는 pending과 metadata도 포함해야 한다(T041). rate 예산은 event completion ingress time의 fixed window를 사용한다.
- 주입 clock/control 검사는 침묵·backpressure 때도 실제 adapter가 poll해야 한다. pure callback 자체의 scheduling이나 OS control latency를 보장하지 않는다.
