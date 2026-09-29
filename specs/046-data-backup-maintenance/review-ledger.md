# 046 순차 설계 리뷰 ledger

기준 branch는 046-data-backup-maintenance, parent `6e4bf30`(045 미완료 보존)이다. 현재 설계만 작성했으며 production freeze/restore/CLI 구현 없음. 045 T010 macOS High 미해결과 전체 목표 잔여를 유지한다.

## 리뷰 입력/순서

specify→plan 이후 고정 tree에서 OCR delegate 실제 전체 문서 host 검토→유효 지적 반영 commit→Codex adversarial --wait 전체 diff 검토→유효 지적 반영 뒤 tasks를 생성한다. OCR 자동 Markdown excluded는 coverage가 아니다. findings/verdict/job/base/head/실제 파일 수를 이 정본에 남긴다.

중점: 모든 background/desktop write fence, pending-intent와 JSON/ledger mixed snapshot, SQLite WAL, verify 부작용, env credential projection 및 profile 재설정, archive resource/path/handle identity, pointer+journal CAS/ambiguous commit, freeze/restore T010 quiesce, stacked branch/PR의 독립 foundation 경계.

아직 두 리뷰 미실행이며 완료/merge-ready로 주장하지 않는다.

## OCR delegate 설계 검토

입력 `6e4bf30..864754a`, total10. 자동 reviewable1(.specify/feature.json), excluded9(Markdown unsupported_ext). host는 Markdown9와 JSON1 전체 diff/원문 및 source context를 실제 검토했다: reviewed10/skipped0/manual coverage100%. 자동 통계로 전체 coverage를 주장하지 않는다. `/private/tmp/aw-046-design-ocr-{preview,rules,host-review}.json` 보존. verdict needs-attention High1/Medium2이며 모두 유효하게 반영한다.

| ID | 지적/반영 | 실제 검증 |
|---|---|---|
| O1 High | Frozen ack 뒤 server crash/desktop close/reconnect 및 새 bootstrap에서 fence 재개 소유권이 빠짐. durable control journal을 bootstrap 이전에 읽고 participant fence는 명시 resolution 전 유지, CAS/legacy participant 거절과 fault/race fixture 정의 | 설계 반영만, production 시험 미실행 |
| O2 Medium | immutable generation과 Serving writer reopen 문구 충돌. immutable archive/staging과 활성 mutable generation을 구분 | 설계 정합성 대조 |
| O3 Medium | structural verifier가 domain/schema/epoch까지 VerifiedBackup으로 과장될 수 있음. StructuralArchive→별도 SemanticArchive→gated RestorableBackup capability 구분, legacy missing/현재 ledger 필수 및 raw JSON schema policy 명시 | 설계 반영만, parser/DB fixture 미구현 |

045 gate3는 parent의 f68c145 코드 증거이고 046 구현 증거가 아니다. OCR 반영 고정 tree에서 다음 Codex --wait는 전체10파일과 이 세 지적을 검토한다.
