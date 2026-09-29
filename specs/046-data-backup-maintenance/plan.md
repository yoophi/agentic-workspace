# Implementation Plan: 데이터 backup·migration·maintenance

**Branch**: `046-data-backup-maintenance` | **Date**: 2026-09-29 | **Spec**: [spec.md](spec.md)

## Summary

실제 app-data inventory를 고정하고 bounded archive verifier를 독립 구현 후보로 둔다. 일관된 live backup과 restore는 모든 server/desktop writer admission, accepted effect drain, macOS process quiesce와 generation commit/recovery가 갖춰진 뒤에 연결한다. 원본 데이터 root를 즉시 이동하거나 production storage freeze를 우회하지 않는다. 045 T010 PENDING/T016 금지 및 전체 서버 전환 잔여는 그대로 유지한다.

## Technical Context

**Language/Version**: 대상 workbench-core Rust edition2021 (다른 workspace crate와 구분), TypeScript 기존 toolchain.
**Primary Dependencies**: 기존 serde/serde_json/rusqlite/hash crate 재사용 후보. archive 압축/새 dependency 없이 strict uncompressed framing을 우선 검토한다.
**Storage**: server6JSON+workbench/ledger.sqlite, desktop3JSON. 기존 SQLite v3 publication/outbox를 복사 검증하되 containment 완료로 해석하지 않는다.
**Testing**: pure parser/manifest fixture, read-only immutable DB 검사, temp staging/reopen fault tests, 실제 maintenance barrier 및 macOS release restore는 gate 뒤 별도 검증.
**Target Platform**: macOS Apple Silicon. 계획된14+ compatibility는 검증 예정, 현재15 probe만 있고 설치본 지원 완료는 아님. Linux/Windows 후속 제외.
**Project Type**: shared application/ports/infrastructure, server/CLI/desktop inbound adapters.
**Performance Goals**: bounded streaming ingress, long operation 시작과 completion 분리, 실제 maintenance 상태 조회/cancel responsiveness를 gate 후 측정.
**Constraints**: production freeze/restore는 045 T010/T016 + 모든 writer/desktop fence + generation reader migration prerequisite. 검증 없는 stop/owner.lock만으로 quiescence 주장 금지.
**Scale/Scope**: store allowlist10개. 기본 검증 후보 limits manifest1MiB/closed stores10/store128MiB/total1GiB, validated nonzero 설정으로 조정 가능. quota 위반은 typed failure이며 데이터 일부 생략 성공 금지.

## Constitution Check

- Monorepo PASS: pure domain model/application/ports는 workbench-core, OS adapter는 infrastructure/host, inbound만 apps. apps/aw-cli는 **예정 신규 composition**, 현 존재를 가정하지 않는다.
- FSD N/A: 신규 UI 없음. 이후 UI는 existing features/entities boundary 유지.
- Hexagonal PASS: port 계약에 filesystem/SQLite/Tauri 구현을 두지 않는다.
- Shared core PASS: headless fixture 먼저; shared UI 없음.
- Atomic verification PASS 계획: workbench-core + host + AW/server affected consumer와 전체8gate. 아직 실행되지 않았다.
- Documentation PASS 계획: docs/workbench-data-backup.md 한국어/Mermaid. Storybook N/A.
- Safety PENDING 실제 기능: owner/path/schema/epoch/generation/crash/quota/credential sentinel을 설계하고 실제 결과로만 readiness를 판정한다.

## Project Structure

- `specs/046-data-backup-maintenance/`: spec/plan/research/data-model/quickstart/review-ledger/checklists/contracts.
- `crates/workbench-core/src/domain/backup.rs`: 순수 inventory/manifest/typed failure 후보.
- `crates/workbench-core/src/application/backup_manifest.rs`: JSON wire decode 및 typed declaration 검사.
- `crates/workbench-core/src/application/backup_verification.rs`: bounded headless verifier 후보.
- `crates/workbench-core/src/ports/backup_store.rs`: snapshot/operation/generation 계약만.
- `crates/workbench-core/src/infrastructure/backup/`: filesystem/SQLite staging adapter(gated).
- `crates/workbench-host/src/maintenance.rs`: 전체 writer admission/idle blocker/generation recovery(gated).
- `apps/agentic-workbench-server/src/main.rs`, 예정 `apps/aw-cli`: public maintenance/backup composition(gated).
- AW native infrastructure/inbound: desktop fence/generation selector/profile 재설정(gated).

## Phases and Dependencies

1. specify→plan→OCR 적용→Codex --wait 적용으로 고정 설계를 검토한다. 이후에만 tasks를 생성한다.
2. 순차 리뷰가 허용하면 **inventory DTO/strict manifest/archive verifier** 및 fixture-only read-only schema validation을 독립 구현한다. production root 접근·store rewrite·runtime bootstrap 호출은 없다. standalone fixture 결과를 consistent live backup으로 주장하지 않는다.
3. 045 T010/T016 실제 증거 뒤 모든 writer admission/token, desktop handshake, accepted intent drain 및 safe process quiescence를 구현한다. Writer inventory와 storage reopen barrier를 별도 완수해야 한다.
4. live SQLite snapshot+JSON epoch, credential projection과 별도 reconfiguration-required 재설정, validated staging generation/activation/recovery를 구현한다.
5. CLI list/create/verify/restore async operation, 실제 release restore/crash/rollback, OCR→Codex final implementation 리뷰/전체 gate/PR CI/squash/main sync를 수행한다.

## Branch and PR Boundary

046은 `6e4bf30`에 stack된 별도 branch이며 `045-process-supervisor` ref/commits를 보존한다. 전체045와 required macOS gate가 미완료이므로 지금 PR를 merge-ready로 선언하거나 foundation-only PR로 목표를 줄이지 않는다. future PR base는 미병합045에 의존함을 명시하고, main merge 순서나 순수 부분 분리는 실제 dependency/tree 대조 및 리뷰 뒤 결정한다. 검증 중 checkout/재시작하지 않는다.

## Constitution Recheck / Readiness

구조 설계는 위 경계를 따른다. 기능 완료·live freeze/restore·deployment는 PENDING. 외부 entitlement blocker와 독립 가능한 archive 검증을 구분하고 전체 목표를 blocked/complete로 축소 판정하지 않는다. setup-plan은 feature path를 확인했으며 extensions.yml/update-agent-context.sh가 없어 hook/context script는 해당 없음이다.
