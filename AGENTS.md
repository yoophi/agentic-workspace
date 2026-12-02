## Personal Notes

<!-- td-agent-instructions:start -->
<!-- td-agent-instructions:version=3 -->

## Working with td

td keeps task context durable across sessions. In a new context, run `td usage --new-session -q` to see current work.

Use your judgment about how much tracking a task needs. For substantive work: `td start <id>`, record progress with `td log`, hand off with `td handoff <id>`, then `td review <id>`.

Closing needs a review. Say who did it (default trusted mode; delegated/strict allow only the first):

- independent session: `td approve <id> --reason "..."`
- a sub-agent: `td approve <id> --reviewed-by "<who>"`
- you: `td approve <id> --self-review --reason "..."`

Prefer a reviewer with its own `TD_CONTEXT_ID`; never name one who did not review.

Run `td usage` or `td <command> --help`.

<!-- td-agent-instructions:end -->

- The user uses Logseq for personal notes.
- The private Logseq graph is located at `~/docs/private-zk`.
- When the user asks to save something as a private Logseq document, save it under `~/docs/private-zk`.

## Documentation

- Store project documentation under `docs/*.md`.
- Use English file names for documentation files.
- Write documentation content in Korean.
- Use Mermaid charts for diagrams and flows in documentation.

## Project Aliases

- `AW` means `apps/agentic-workbench`.
- `AC` means `apps/ask-code`.
- `MA` means `apps/markdown-annotator`.
- `GE` means `apps/git-explorer`.
- `HL` means `apps/hushline`.

## Versioning

- Use calendar versioning (CALVER) for AW, MA, GE, and HL release artifacts.
- Use the `YYYY.M.PATCH` format for stable releases and `YYYY.M.PATCH-rc.N` for release candidates, for example `2026.8.1-rc.1`. `PATCH` is the positive, monotonically increasing release number within that month, not the calendar day.
- Apply CALVER only when producing a release build by overriding the Tauri bundle version at build time.
- Do not change versions in `package.json`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, or any `Cargo.lock` merely to produce a CALVER build.
- Keep all desktop application artifacts on the same CALVER during a coordinated workspace release unless the user explicitly requests independent versions.

## Frontend Architecture

- Write app frontend code under `apps/*/src` using Feature-Sliced Design.
- Keep app composition and routing state in `app`.
- Put screen-level UI in `pages`.
- Put user actions and business interactions in `features`.
- Put domain models, domain API adapters, and domain-specific helpers in `entities`.
- Put reusable cross-domain utilities and UI primitives in `shared` when they are not shadcn/ui registry components.
- Keep shadcn/ui generated components under `components/ui` and import them from there.
- When creating components, design them for reuse instead of coupling them to one screen unless the component is truly screen-specific.
- Register reusable components in Storybook.
- Manage Storybook stories according to atomic design categories: atoms, molecules, organisms, and pages.
- Put cross-app reusable TypeScript modules under `packages/*` when they do not depend on a specific Tauri app shell.

## Tauri Backend Architecture

- Write Tauri backend code under `apps/*/src-tauri/src` using hexagonal architecture.
- Keep pure domain models in `domain`.
- Keep ports in `domain` or in a dedicated top-level `ports` module, and use one location consistently per app. `agentic-workbench` uses `ports`.
- Keep only port definitions in a `ports` module; adapter implementations belong in `infrastructure`.
- Keep use cases and business rules in `application`.
- Keep inbound adapters such as Tauri commands in `inbound`.
- Keep outbound adapters such as JSON file persistence in `infrastructure`.
- Do not let `domain` or `ports` depend on Tauri, filesystem APIs, or JSON storage details.
- Do not put persistence logic directly in Tauri commands; commands should delegate to application services through ports/adapters.

<!-- OPENWIKI:START -->

## OpenWiki

This repository has a generated `openwiki/` evidence index. It is optional just-in-time context, not required startup reading.

- Do not enumerate, preload, or search wikis at task start. Use retrieval when the user asks for it, when unfamiliar architecture or dependency behavior materially affects the task, or when source inspection leaves an important uncertainty. Stop once the question is grounded.
- When those conditions apply and OpenWiki retrieval tools are available, use `openwiki_search` for just-in-time context and `openwiki_read` for the relevant complete sections. If search returns `workspace_required`, ask which listed workspace to use and retry with its ID.
- Use `openwiki_list_workspaces` or `openwiki_list_wikis` when workspace membership itself needs to be discovered.
- If the retrieval tools are unavailable, read `openwiki/quickstart.md` and follow its links to the relevant pages.
- Treat source code and tests as authoritative. A brief's unknowns and review items are verification gaps, not automatic requirements.
- Prefer the narrowest quiet validation that proves the changed behavior. Preserve complete failure output.

Use the repository's documented maintenance process to refresh generated pages after source changes. Check its configuration and completed runs before relying on automatic updates. Do not hand-edit generated OpenWiki pages unless explicitly asked; prefer updating source code/docs and letting OpenWiki regenerate.

<!-- OPENWIKI:END -->
- Run Cargo through cargo gc: `cargo gc build`, `cargo gc test`, `cargo gc clippy`, and so on.
