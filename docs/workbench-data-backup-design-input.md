# 다음 구체 작업: macOS 데이터 backup/migration 경계

조사 기준: 045 `ffd8a00`; 이번 전체 AW delivery는 macOS-only. browser/VS Code/Logseq 설명 작업을 구현 범위에 추가하지 않는다.

## 현재 구현 증거

- `crates/workbench-core/src/infrastructure/data_paths.rs`: JSON4 + `workbench/ledger.sqlite` 경로, 동일 기존 app-data 사용. one-time import나 전체 archive/migration facade는 없음.
- `storage_coordinator.rs`: aggregate별 shared lock/revision/recover-from-backup. 네 저장 파일 snapshot 전체 transaction은 아님.
- `fs/acp_session_store.rs`: 별도 인스턴스 io_lock과 temp+rename.
- `orchestration/store_boundary.rs`: 정규화한 파일별 process-global lock과 transaction guard; coordinator 밖.
- `sqlite_ledger.rs`: SQLite schema3 additive migration와 publication/outbox transaction, 기존 v2 보존/handshake 회귀 통과. multi-file migration/backup을 대신하지 않음.
- `workbench-host/src/lifecycle/lock.rs`, `server.rs`: owner lock이 runtime/storage 종료까지 유지되며 unknown newer schema를 읽기 전용 거절. maintenance mode 전역 snapshot freeze/restore commit gate는 없음.
- server main: serve/ensure/status/stop 등 daemon CLI. `aw backup create/verify/restore` facade 없음.
- 044 정본: 단계5 (e) backup/restore/preflight/staging/rollback, (f) 설치/업데이트 미완료.

## 다음 SpecKit specify/plan 범위

1. 정본 데이터 inventory와 ownership: server6JSON+ledger/outbox, desktop-local3JSON, runtime-only 제외. 각 파일 실제 경로/lock/schema/source-of-truth를 고정한다.
2. archive manifest/version/hash/size/ownership·quota·credential 제외/경로 traversal·symlink race 검증과 typed failure; 환경/credential/raw protocol logging을 기본 archive에 넣지 않는다. 외부 Git/worktree 원본은 제외이며 사용자 domain 데이터를 편의상 누락하지 않는다.
3. consistent snapshot epoch: coordinator/ACP/orchestration/SQLite 모두를 묶는 maintenance reservation 또는 명시된 offline source fixture 경계. SQLite live WAL 파일 단순 copy 금지, ledger와 JSON revision/cursor의 한 시점 정합성 정의.
4. preflight→snapshot→staging→validate→commit→readiness checkpoint와 fsync/atomic replacement/rollback, disk-full/read-only/corrupt/mid-commit crash recovery, same operation retry idempotency.
5. backup verify와 archive/parser·격리 temp store fault/reopen 시험은 OS agent process 없이 독립 가능 후보. actual production storage freeze/CLI wiring과 restore/update는 순차 설계 리뷰가 허용한 의존성을 따르며 active child 처리/daemon quiesce 필요 부분은 T010 실제 증거 뒤다.

## 유지하는 hard gate와 외부 조건

macOS ES 승인 entitlement/profile, matching 서명/설치본, 사용자 activation/TCC, event gap/complete live-set recovery/exact identity signal은 미완료다. archive foundation을 이유로 T016/production process migration이나 실제 restore/update 안전성을 완료하지 않는다. owner lock 획득만으로 이전 crashed server의 escaped child cleanup 완료를 주장하지 않는다.

## 순서

현재 output/fixture final OCR→Codex 및 필요한 gate를 마친 뒤, 다음 독립 작업으로 data inventory + archive/maintenance 계약의 SpecKit specify→plan을 시작한다. 고정 설계 tree에서 OCR delegate→Codex --wait로 consistent snapshot과 독립 구현 경계를 판정한 뒤 tasks/implement로 진행한다. 기존045는 그대로 미완료이고 Linux/Windows는 후속이다.
