# Contract: Platform containment

## 현재 적용 범위

2026-09-29 사용자 결정으로 이번 delivery의 필수 지원/배포/완료 대상은 macOS Apple Silicon이다. Linux/Windows 계약과 증거는 후속 범위로 보존하고 현재 gate·잔여 완료 수에서 제외한다. macOS 보장 수준은 유지한다.

## macOS 채택 후보와 hard gate

- ordinary keeper+nonce/start identity 방식은 env-clear+new-session 이탈과 combined crash에서 실패했다. nonce inventory나 group=0을 전체 descendant 완료 판정으로 사용하지 않는다.
- 현재 후보는 macOS 11+ 표준 Endpoint Security client를 포함한 signed system extension/broker다. 새 macOS 27+ descendant client는 이번 macOS 15 배포 해법이 아니다.
- SDK link와 ad-hoc bundle shape는 성공했지만 entitlement-bearing client activation, TCC, event/crash/identity matrix는 아직 미입증이다. typed `not_privileged`/`not_entitled` 관측을 containment PASS로 세지 않는다.
- Apple 승인 entitlement와 matching Developer ID/profile, 사용자 extension 승인/Full Disk Access, 설치·업데이트·제거 경로가 실제 release-shaped artifact에서 검증되어야 한다.
- launch 전에 attempt owner/recovery anchor를 reserve하고 검증된 observer가 root/descendant identity를 놓치지 않는 birth/adopt 경계를 확인한 뒤에만 publication을 허용한다. event observation만으로 containment나 exact signal을 가정하지 않는다.
- env-clear/exec, leader 조기 종료, 새 group/session, double-fork/reparent와 control FD close 뒤에도 모든 live descendant를 안전하게 확보·종료해야 한다.
- signal은 audit token 또는 동등한 재사용 안전 OS identity로 수행한다. `start time 확인 → kill(pid)`만으로 완료하지 않는다.
- event loss/sequence gap, observer reconnect/death는 containment-lost이며 readiness를 내리고 검증된 durable recovery ownership으로 정리한다. 안전한 재획득이 불가능하면 fail-closed하고 성공을 반환하지 않는다.
- keeper는 보조 group/pipe/wait 경로다. keeper death를 감시하고 adoption 전 death는 abort, publication 뒤 death는 containment-lost/takeover로 처리한다. observer/server/keeper가 모두 죽은 경우에도 next startup이 unfinished anchors를 reconcile한 뒤 readiness를 연다.
- transient domain helper도 durable containment anchor에서 제외하지 않는다. publication winner와 resolver abort의 CAS, outbox 계약은 `process-lifecycle.md`를 따른다.
- cleanup complete는 검증된 descendant live set 0과 identity 재획득/관측 gap 없음, direct child/keeper wait 완료를 모두 만족해야 한다. 빠른 leader exit나 group=0만으로 종료 판정을 내리지 않는다.
- observer journal에는 재사용 안전 identity/lineage/sequence와 durable cursor를 요구하되 birth-before-commit crash나 observer 부재 중 birth를 자동 해결한다고 가정하지 않는다. T007은 그 gap의 안전한 OS ownership/complete-set 복구를 실제 입증한다. 불가능하면 ES 후보를 거절하고 T010을 PENDING으로 유지한다.
- 위 ownership/recovery/signaling이 T010에서 실제 통과하기 전 T016/production launcher/consumer migration은 금지다.

## macOS 필수 실제 검증표

| Scenario | Required outcome |
|---|---|
| graceful direct child | graceful 종료와 wait 완료 |
| signal-ignore force fallback | deadline 후 force tree kill |
| grandchild tree / leader early exit | live descendant 0 |
| new process group/session | 안전한 descendant 추적/종료 |
| double-fork / reparent / control FD close | 동일 attempt ownership 유지 |
| env cleared before exec | env에 의존하지 않는 identity 유지 |
| rapid exit before publish / cancel during adopt | winner·child cleanup·reply 정합성 |
| server hard kill | descendant 0 또는 next-start 안전 recovery 완료 |
| observer/keeper hard kill while server live | containment-lost·readiness 하강·cleanup takeover |
| server + observer/keeper hard kill | startup reconcile-before-readiness |
| event loss / reconnect | gap 감지·quarantine·안전한 전체 identity 재획득 |
| identity-check/signal PID reuse control | unrelated process 생존, exact identity만 종료 |
| stdout/stderr pressure | bounded memory·cancel responsiveness·protocol 정확성 |
| unreaped direct child | 0 |
| installed artifact / OS compatibility | entitlement·activation/TCC·서명/업데이트·최소 지원 OS 실제 증거 |

macOS 15 actual API probe가 현재 증거다. 기존 macOS 14+ 계획 범위는 호환 검증 예정이며 macOS 14 actual 설치본 증거가 없으므로 지원 완료로 선언하지 않는다. 최소 지원 OS 변경이 필요하면 별도 사용자 scope 결정을 거친다.

## 후속 보존 — Linux (이번 범위 제외)

ordinary keeper+nonce는 env-clear 이탈을 발견하지 못했다. delegated systemd service의 `clone3(CLONE_INTO_CGROUP)` birth placement는 실제 통과했지만 installed daemon crash/startup recovery/direct-launch fail-closed는 미완료다. 기존 fixture/CI 증거는 보존하고 새 구현/검증은 시작하지 않는다.

## 후속 보존 — Windows (이번 범위 제외)

- Job Object를 만들고 kill-on-close를 설정한다.
- payload primary thread는 suspended 상태로 생성한다.
- process를 Job에 assign한 뒤에만 resume한다.
- breakaway flag를 허용하지 않는다.
- assign/resume 실패는 process terminate+wait 뒤 spawn failure다.
- server crash로 마지막 Job handle이 닫히면 전체 associated tree가 종료된다.


명시적 Job close와 owner hard-kill은 actual CI에서 통과했다. rapid-exit/adopt-cancel, graceful/force와 PID-reuse control 잔여는 후속이며 이번 완료 수에 합산하지 않는다.
