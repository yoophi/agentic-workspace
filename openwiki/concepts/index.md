# Files

- [공유 코드와 보조 앱](shared-code-and-apps.md) - Git, Markdown annotation, ACP, Workbench 클라이언트 공유 계층의 실제 소비자와 승격 경계를 설명한다. 앱별 Tauri 어댑터와 공유 계약을 안전하게 변경하는 데 필요한 검증 범위를 정리한다.
- [SpecKit-based change design](spec-driven-development.md) - A verifiable workflow for designing large changes with SpecKit artifacts, the repository constitution, Workbench seams, generated contracts, and focused tests.
- [Workbench 상태·영속성·신뢰성 모델](workbench-state-and-reliability.md) - Explains which Workbench state is durable in JSON or SQLite and which is limited to a server epoch, plus the recovery and retry guarantees at restart, interruption, and shutdown.
