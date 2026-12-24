# Changes

## 2.0.0-rc.3

- Install without Rust using `install.ps1` on Windows or `install.sh` on macOS and Linux.
- Shorten the README to a chat-first quick start and move the details to `docs/reference.md`.
- List only the everyday commands in `oxrelay --help`. Every other command still works.
- Build a handoff from the end of a Claude Code session with `handoff recover`, for example after its usage limit ran out.
- Show the age of the latest handoff and the commits made since then in `handoff resume`.
- Enroll a new personal project from chat with `project detect` and `project onboard`. The assistant shows the plan and waits for approval.
- Ask assistants to offer a handoff after larger work. Run `doctor --fix` to update existing Desktop guides.

## 2.0.0-rc.2

- Open the keyboard dashboard with a bare oxrelay command.
- Route matching tasks to selected, installed skills in each personal provider guide.
- Preview and confirm backed-up guide repairs with doctor. Unscoped doctor now checks personal only.

- Choose Lite, Standard, Advanced or Custom and export portable, validated setup preferences.
- Review pinned skill and executable recommendations, select destinations and roll back managed installs.
- Limit resume output by task and character count. Use `handoff resume --all` to preserve the previous behavior.
- Run `oxrelay init` for guided personal setup, selective project imports, legacy migration, optional Git-local instructions and MCP, backups and privacy checks.
- Use `oxrelay discover` for the previous read-only inventory.
- Add opt-in personal Markdown storage with exact project mappings and a readable latest handoff.

## 1.3.0

- Initialize repository documents, audit local policies and sync community templates from another registered root.
- Check sensitive paths before publishing with an optional pre-push hook.
- Select a separate Codex account directory per invocation without moving credentials.

- Include support, conduct and branding guidance with distributed archives and Rust packages.
- Document personal setup, context boundaries and independent forks in the quick start.

## 1.2.0

- Launch Claude Code or Codex from a matching registered root with per-process personal homes. Setup can write missing profile guides.
- Capture a short handoff from the terminal. Resume also works before the first handoff.
- Exclude provider homes from project registration and reject imports from protected project folders.
- Add an offline demo, native archive verification and a tag-triggered release workflow.

## 1.1.0

- Guide personal profile setup and preserve existing directories.
- Check GitHub refs for updates, archive replaced snapshots and sync selected provider copies with one rollback ID.

## 1.0.1

- Reject cross-profile local sources for skill, registry and agent operations.
- Allow exact MCP configuration removal after revoking a project. Context access remains disabled.

## 1.0.0

The first packaged build consolidates the development milestones below. Versions 0.3 through 0.6 describe feature groups in this checkout and were not published separately.

- 0.3 adds per-profile snapshots, a public GitHub source and install-time content checks.
- 0.4 adds portable role definitions, native agent rollback and an MCP inventory that omits configuration values.
- 0.5 adds an interactive profile browser with destination selection and installation from the local registry.
- 0.6 adds three read-only MCP tools and opt-in, project-specific configuration.
- 1.0 adds regression tests, packaging and checks for Linux, macOS and Windows. The registry does not support private GitHub repositories. Profile boundaries do not provide OS isolation.

Existing 0.2 project records and skill transaction journals remain readable. No automatic migration runs at startup. The history display now includes resource kind and source when available.

## 0.2.0

Project allowlist, scoped Markdown notes, handoff history and privacy checks.

## 0.1.0

Profile registration, local skill management, previews, history and rollback.
