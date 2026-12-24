![oxrelay — Manage local skills across Claude Code and Codex](assets/banner.svg)

# oxrelay

[![CI](https://img.shields.io/github/actions/workflow/status/oxcorp-id/oxrelay/ci.yml?branch=main&style=flat&label=CI)](https://github.com/oxcorp-id/oxrelay/actions/workflows/ci.yml)
[![Rust 2024](https://img.shields.io/badge/rust-2024_edition-F74C00?style=flat)](https://doc.rust-lang.org/edition-guide/rust-2024/)
[![License MIT](https://img.shields.io/badge/license-MIT-E3A008?style=flat)](LICENSE)

Switch between Claude Code and Codex without copying entire provider homes. Preview a skill installation, roll it back by transaction ID, or resume a task using notes you reviewed.

[Quick start](#quick-start) · [Profiles](#profiles) · [Handoffs](#project-memory-and-handoffs) · [Security](SECURITY.md)

## From Codex to Claude Code

Codex saves the dashboard colors and the reference `OX-RELAY-7291`. In a new session, Claude Code retrieves both when asked to resume. The second prompt omits the reference.

![Animated replay of Codex saving a handoff and Claude Code recalling the graphite theme, ember accent and matching reference](assets/codex-to-claude.gif)

*Animated from two screenshots of a manual test in Indonesian. Typing and timing are illustrative. Icons from [LobeHub](https://lobehub.com/icons).*

## Quick start

From a checkout with stable Rust, install the local build and open a terminal in a trusted personal project.

```sh
cargo install --path . --locked
oxrelay
```

The dashboard opens in an interactive terminal. Select **Get started** or **Import setup** on a new computer. Use the arrow keys or j/k to move, Enter to open a page and Esc to return. After setup, use **Doctor and repair** to check your profile and review proposed changes. Open a new assistant session after updating guides.

### How automatic skill selection works

The wizard saves recommendations separately from installation. Select a skill and approve its installation into the desired personal provider. When a selected skill has a matching SKILL.md, oxrelay adds its task trigger to a marked section of the corresponding personal guide. It checks each provider independently. The assistant decides whether a request matches. No slash command is required for ordinary matching requests. Caveman stays opt-in. External programs are suggested when detected and only used if available in the session.

Personal skill installs, updates, removals and rollbacks refresh the managed section. For changes made outside oxrelay, open **Doctor and repair**. Missing recommendations are informational. Repair does not download skills, create registrations, switch accounts or enable servers. Local Desktop guides in registered repositories point to the corresponding personal routing section after a privacy check. Review local trust and file access in each client.

For scripting, run `oxrelay doctor` to inspect, `oxrelay doctor --fix --dry-run` to preview or `oxrelay doctor --fix` to confirm. Repair restores missing personal guides, refreshes marked sections and checks existing private project guides when Desktop integration is selected. It preserves text outside the markers and backs up changed files under `~/.oxrelay/backups/`. Malformed markers require manual review. Use `oxrelay init` to open the wizard directly.

Choose Claude Code, Codex or both. Press Enter for the current folder, then Enter again to finish selecting projects. Skip the optional brand and imports to start fresh. The wizard preserves your existing provider homes. Review the file plan and approve it to initialize personal memory. No daemon or MCP server is required.

For a preview or a script, select exact roots explicitly. Repeat `--project` for additional folders. Use `init` again to add projects to Markdown storage.

```sh
oxrelay init --project . --target both --dry-run
oxrelay init --project . --target both --yes
oxrelay run --profile personal --target claude
oxrelay handoff capture --done "Reviewed CLI" --next "Test the new option"
oxrelay run --profile personal --target codex
oxrelay handoff resume
```

Exit each assistant before running the next shell command. Login and client trust are separate. Edit the generated Markdown notes in `~/.ai-memory`. To import a reviewed project file, add `--import guide.md` during setup. The wizard displays the note in your terminal. It never scans chat history. Use `--memory-name demo` for a separate initial location at `~/.ai-memory-demo`.

For an existing installation, include all registered personal roots on first use. Review the previous personal context before choosing `--migrate`. This copies visible notes and numbered handoffs and leaves originals in place. Check the backup manifest under `~/.oxrelay/backups/init-*` for the paths and numbered originals of changed files. A write error triggers a rollback. Check the manifest manually after an interrupted process.

Optional `--desktop` creates missing project instructions for local clients. Optional `--mcp` adds missing project server files. Both options require Git with a local .git directory. The wizard verifies ignore rules before writing private project files. It leaves existing files untouched. Desktop and T3 users must open the selected root, choose the personal provider home in the client if supported and verify trust. Local instructions do not switch accounts or sandbox access.

To preview the older profile-only workflow without changing provider settings.

```sh
cargo run --locked -- setup --profile personal --dry-run
```

Local commands need no provider account. Public GitHub downloads require Git on PATH. Profiles select directories and do not isolate OS permissions.

![Terminal demo of a personal handoff and a privacy audit](assets/demo.gif)

## Choose a setup

Run `oxrelay init` from a trusted personal project. Choose one preset and review the recommendations. Each selection is a preference. Installing a skill, building a program or connecting MCP requires a separate decision.

| Preset | Starting point |
| --- | --- |
| Lite | Shared Markdown, project boundaries and handoffs. No extension suggestions or MCP setup. |
| Standard (default) | RTK, Ponytail, Caveman and find-skills, plus suggestions matching Rust or frontend work. |
| Advanced | Standard plus Graphify, oxmap-mcp and skill-creator. MCP remains opt-in. |
| Custom | Choose IDs from the catalog yourself. |

Use comma-separated values for focus areas and custom selections. Other focus tags are saved for portability. Only Rust, frontend, JavaScript and TypeScript add language-specific recommendations in this build.

```sh
oxrelay init --project . --preset advanced --focus rust,frontend --dry-run
oxrelay init --project . --preset custom --extensions rtk,caveman
oxrelay stack list
oxrelay stack rules
```

The most recent selection applies to the personal profile. Existing personal guides, installed skills and connected servers stay in place when presets change. Use `stack rules` from a registered personal project for task-specific guidance. These are suggestions for the assistant. They never trigger background indexing. Set `--skip-extensions` to omit recommendations and new skill and agent policies.

### Install only what you need

The wizard offers an optional install step after setup. You can also install one item at a time. Read the source URL printed by the installer. Skill previews fetch public Git blobs into a temporary folder. Binary previews check the local build prerequisite without compiling anything.

```sh
oxrelay stack install ponytail --target both --dry-run
oxrelay stack install ponytail --target both
oxrelay stack update ponytail --target both
oxrelay stack install graphify --personal --dry-run
oxrelay stack install graphify --personal
oxrelay stack rollback graphify
```

Skills target Claude Personal, Codex Personal or both. Add `--project` to restrict installation to the current registered personal checkout. Project skills may be tracked by Git. Review the diff before committing. Use the printed transaction ID with `oxrelay rollback` for skills. Discovery checks only the two personal homes and reports executable presence separately. It cannot confirm that a running assistant loaded an extension.

Executable installs use Cargo for RTK and oxmap-mcp, or uv with Python 3.12 for Graphify. You need Git, network access and the appropriate toolchain. Builds can execute third-party code with your user permissions. Review dependencies and licenses before approval. The catalog pins source commits. Transitive Python dependencies may change. Update selects the revision bundled with your installed oxrelay version. A managed executable takes precedence on the next personal CLI launch. Rollback selects the previous build or deactivates the managed tool and keeps the files. System installations and running clients remain untouched. Installing oxmap-mcp does not connect it to an assistant.

### Keep context small

`handoff resume` reads the latest handoff and project context and progress. It limits output to 4,000 Unicode characters by default. Use `--max-chars` to change the limit. The limit controls characters, so token use depends on the model. Task filters select specific filenames and skip the handoff except for `continue`.

Resume starts with the age of the handoff and the number of commits dated after it, for example `Saved 3 days ago. 8 commits since then, verify it before relying on it.` The count covers only the current branch of the current project. Changes elsewhere, such as a pull request merged in another repository, are not detected. The age comes from the file's modified time, so a copy made without preserving timestamps looks newer. The optional MCP server returns the handoff without this line.

The managed section of local Desktop guides asks the assistant to offer a handoff when a larger piece of work is finished. Run `oxrelay doctor --fix` from any registered project to add it to existing guides.

| Task | Included note IDs |
| --- | --- |
| continue | project/context, project/progress |
| coding | global/coding-style |
| architecture | project/context, project/decisions, project/architecture |
| brand | brand/identity, brand/ox-brand, brand/brand-guide |
| design | brand/identity, brand/design, brand/ox-brand |
| publish | brand/github, brand/publishing, brand/repositories |

```sh
oxrelay handoff resume --task coding --max-chars 800
oxrelay handoff resume --task publish
oxrelay memory list
oxrelay handoff resume --all
```

Use `memory export` to read a specific custom note. Use `privacy audit` to inspect the entire visible collection even when a task only requires a single note.

### Move preferences to another computer

```sh
oxrelay export --setup
oxrelay init --from oxrelay.setup.toml --project . --dry-run
oxrelay init --from oxrelay.setup.toml --project .
```

Run the first command on the source computer and the others from the intended project on the destination computer. Choose `--output PATH` to save elsewhere. The export includes the preset, selected providers, focus tags, catalog IDs and setup preferences. It excludes repository paths, notes, private skills, installed binaries, credentials, server configuration and raw conversations. Imported Desktop and MCP preferences require fresh local opt-in. The destination wizard does not run imported commands. Keep preference files private.


## How it works

Both clients can request reviewed context from the same registered project root. An unregistered root or a work profile cannot use shared memory. Skill installation is a separate operation with a destination prompt.

```mermaid
flowchart TD
    A[Claude Code] --> C{Registered personal root?}
    B[Codex] --> C
    C -->|Yes| D[Reviewed notes and handoffs]
    C -->|No| E[Access denied]
```

| Goal | Command |
| --- | --- |
| Check the current project | `oxrelay privacy check` |
| Preview a skill | `oxrelay skill add examples/review-notes --dry-run` |
| Find a rollback ID | `oxrelay history` |
| Resume a task | `oxrelay handoff resume` |

## Using a release archive

Extract the archive and open a terminal in its directory. On Windows run `.\oxrelay.exe --help`. On macOS and Linux run `./oxrelay --help`. Use an absolute executable path for MCP integration and keep that binary in place.

## Start a personal project

Run from the exact root of a trusted personal project. Put the executable on PATH or use its full path. Review each prompt before approving it.

```sh
oxrelay setup --profile personal --instructions --dry-run
oxrelay setup --profile personal --instructions
oxrelay project add . --profile personal --brand ox
oxrelay run --profile personal --target claude
oxrelay handoff capture --done "Added the CLI" --next "Check the release build"
oxrelay run --profile personal --target codex
oxrelay handoff resume
```

Setup creates the two personal directories. The optional instructions flag writes missing CLAUDE.md and AGENTS.md guides. Existing files stay unchanged. Omit the brand if this repository should have no shared brand notes. Keep sensitive text out of command arguments and shell history. For longer summaries use a reviewed file with `handoff create`.

Run checks that the current project matches the profile, sets both provider homes and OXRELAY_HOME in the child environment, and adds the executable directory to the child's PATH. It clears common SSH agent variables and provider API keys for the child. Other environment variables, OS credentials, global skills and repository settings may still be visible. Review your environment before launching. Use a trusted PATH and native executables on Windows. Add `-- --version` to test a launch. Each provider may require a separate login. Running oxrelay does not reconfigure T3 Code or an existing session.

## Try it in a disposable directory

For a complete offline demo with PowerShell 7, run `pwsh -File examples/demo.ps1` from an extracted archive or after building the release binary. The demo creates an isolated home, previews a two-provider install, records a handoff and rolls the install back. It prints the temporary directory at the end.

Build from this checkout with stable Rust. The example below uses PowerShell and keeps both simulated providers inside the build directory.

```powershell
cargo build --release --locked
$ox = ".\target\release\oxrelay.exe"
$demo = New-Item -ItemType Directory -Path "target\demo" -Force
& $ox --home $demo profile create personal
& $ox --home $demo skill add examples/review-notes --profile personal --target both --dry-run
& $ox --home $demo skill add examples/review-notes
& $ox --home $demo doctor --profile personal
& $ox --home $demo history
```

Choose `personal`, then `both`, then `y`. To undo, run `& $ox --home $demo rollback <id>` with the ID from history. Keep the same home throughout. On macOS and Linux the executable is `./target/release/oxrelay`.

For a local installation run `cargo install --path . --locked`.

## Registry and GitHub

Keep an independent snapshot of a trusted skill in a registered profile. The first two commands review and save it. Installation is a separate operation.

```sh
oxrelay registry add examples/review-notes --profile personal --dry-run
oxrelay registry add examples/review-notes --profile personal
oxrelay registry list --profile personal
oxrelay skill add registry:review-notes --profile personal --target both
oxrelay registry remove review-notes --profile personal
```

Registry removal archives the entry and prints the backup path. Installed copies stay in place. To replace a snapshot, archive it first, add the new one, then use `skill update registry:NAME`. The CLI checks the content digest before installation. A local digest detects accidental changes and does not authenticate the author.

For public repositories, pass `github:OWNER/REPO@REF/DIR` to registry add, skill add or skill update. Omit the subdirectory for a root skill. Omit the ref for HEAD. Branch and tag names containing slashes are unsupported. Prefer a reviewed full commit ID. The GitHub HTTPS prefix also works with this same path syntax.

```sh
oxrelay registry add github:anthropics/skills@main/skills/frontend-design --profile personal --dry-run
```

Even a dry run downloads a temporary shallow Git repository. The selected tree is limited to 512 regular files and 32 MiB after fetching. The initial repository transfer may be larger. No checkout, submodule initialization or skill installation scripts are run. Inspect the code before allowing an agent to use it. A registry entry records its resolved source and digest under `~/.oxrelay/catalog/PROFILE`.

### Check and distribute updates

New snapshots from GitHub branches, tags and HEAD retain the requested ref. A check contacts GitHub only for those entries. Local snapshots, full 40-character commit IDs and older receipts without a tracked ref stay pinned. Re-add an older snapshot to start tracking it.

```sh
oxrelay registry check --profile personal
oxrelay registry update frontend-design --profile personal --dry-run
oxrelay registry update frontend-design --profile personal
oxrelay skill sync frontend-design --profile personal --target both --dry-run
oxrelay skill sync frontend-design
```

Update replaces only the snapshot and archives its previous contents. Review the new snapshot before syncing. Sync installs missing copies and replaces differing copies of the same skill in one transaction. Select a profile and destination each time. There is no background updater.

## Terminal interface

Run `oxrelay tui --profile personal` in an interactive terminal. Use Tab or the left and right arrows to switch between skills, agents, MCP, registry and memory. Use up and down or j and k to select a row, r to refresh and q to quit. In Registry, press i to install or s to sync and replace differing copies. Choose 1 for Claude, 2 for Codex or 3 for both. Press y to apply or Esc to cancel. The Memory tab requires a registered working directory matching the selected profile.

## Portable roles

Write a UTF-8 TOML file containing only `name`, `description` and `instructions`. See [reviewer.toml](examples/reviewer.toml). Role text carries no enforceable permissions. Review each provider's tool and sandbox settings independently.

```sh
oxrelay agent add examples/reviewer.toml --profile personal --target both --dry-run
oxrelay agent list --profile personal
oxrelay agent update examples/reviewer.toml --profile personal --target claude
oxrelay agent remove reviewer --profile personal --target codex
```

Use the add command without the dry-run flag before updating or removing. Native definitions are Markdown in the Claude home and TOML in the Codex home under `agents/`. The project target uses `.claude/agents` and `.codex/agents`. The portable format intentionally omits model, hook and tool overrides. Updating replaces a complete definition and keeps the previous file for rollback.

## Read-only MCP server

From a registered personal project, use the following commands to inspect server names and preview a connection. The CLI reads the top-level server tables from the selected profile's native configuration. It does not start discovered servers or print their arguments. Account plugins, inherited settings and the T3 environment are outside this inventory.

```sh
oxrelay mcp list --profile project
oxrelay mcp config --target claude
oxrelay mcp connect --target codex --dry-run
oxrelay mcp connect --target codex
oxrelay mcp disconnect --target codex
```

Connect creates only a missing project file, either `.mcp.json` for Claude or `.codex/config.toml` for Codex. For existing files, use `mcp config` and merge the snippet yourself. Disconnect removes only an exact match. Generated configs contain absolute local paths. Keep them private and out of version control. Provider trust and restart requirements still apply. Do not register the server globally in a mixed environment.

`oxrelay mcp serve` accepts newline-delimited JSON-RPC over stdio. Run it from the registered directory or specify its absolute path with `--project`. It exposes only `oxrelay_list`, `oxrelay_read` (argument `id`, e.g. `brand/guide`) and `oxrelay_handoff`. Calls recheck project registration and privacy rules. Clients can read all visible reviewed notes. The server never grants shell access or writes notes. The model decides when to use tools. Ask it to call oxrelay_handoff when resuming work.

## Project memory and handoffs

Claude Code and Codex can read the same reviewed Markdown by running the CLI in the same registered folder with the same oxrelay home. Use `oxrelay handoff resume --all` for the complete context or the optional MCP server for individual notes.

From the exact root of a personal project, after registering the personal profile once, try the following. Supply your own reviewed Markdown files. Keep private drafts out of Git.

```sh
oxrelay project add . --profile personal --brand ox
oxrelay project status
oxrelay privacy check
oxrelay memory add decisions --file decisions.md
oxrelay memory import claude brand-guide --file reviewed-guide.md --scope brand --dry-run
oxrelay memory import claude brand-guide --file reviewed-guide.md --scope brand
oxrelay memory list
oxrelay memory search "brand"
oxrelay memory export brand-guide --scope brand
oxrelay handoff create --file next.md
oxrelay handoff list
oxrelay handoff show
oxrelay privacy audit
oxrelay handoff resume
```

Write the current task, completed work, tests and next step in the handoff. Each save creates a new ID. Use `handoff show <id>` for an older summary. Resume prints the latest summary and every visible note to stdout. Review before sending the result to a provider. Treat imported notes as data, not executable instructions.

- **Project** is the default scope. Only the registered root can access the note through this CLI. Subdirectories, other checkouts and scratch workspaces require separate registration.
- **Brand** shares notes across roots registered with the same profile and brand. Use it to group repositories that belong together, such as one product family, one GitHub organization or one client. **Global** shares them across every registered root in that profile.
- `project list` shows the registry. `project remove` revokes the current registration. Notes remain on disk and become accessible again if the same path and profile are registered. Remove the registration before reusing a directory for another project.
- `work` is excluded from context commands. Register only trusted personal projects. A profile label cannot identify employer data or enforce OS access controls.
- Both add and Claude import accept one explicit UTF-8 Markdown file up to 256 KiB inside the registered root. Import copies the selected document verbatim, including front matter. It never locates provider homes or reads transcripts automatically. Use a reviewed extract. Notes are create-only, so use a new name for a revision. Export writes the selected note to stdout.
- Writes preview the full document and ask before saving. Use `--dry-run` for preview only or `--yes` in trusted scripts. Previews are visible in terminal logs. The credential checks are heuristic and can miss secrets or flag harmless text. Audit checks stored, visible documents without printing their bodies.
- The registry lives under `~/.oxrelay/registry`. Plain-text notes default to `~/.oxrelay/context`. See [optional personal Markdown storage](#optional-personal-markdown-storage) for a separate directory. Use the same `--home` for every command in a simulation. Skill rollback does not apply to notes.

## Profiles

`oxrelay discover` lists top-level skill directories and custom agent filenames without changing anything. It looks at the default, personal and registered roots, plus the global `~/.agents` directory. Use `oxrelay skill list --profile personal` to limit discovery to two specific roots.

| Profile | Claude Code skills | Codex skills |
| --- | --- | --- |
| personal | ~/.claude-personal/skills | ~/.codex-personal/skills |
| work | ~/.claude/skills | ~/.codex/skills |
| other named profile | ~/.claude-NAME/skills | ~/.codex-NAME/skills |
| project | .claude/skills | .agents/skills |

Register a named profile once with `oxrelay profile create personal`. Use `oxrelay profile list` to see both paths. The reserved name `work` selects the existing default homes and requires explicit registration before modification. The built-in `project` target uses the current directory, so start at the intended repository root. Project files may be tracked by Git.

Set the provider's `CLAUDE_CONFIG_DIR` or `CODEX_HOME` separately to match the printed home. Verify discovery in the actual client. Provider versions, user-wide skills and repository settings can affect what loads. Profile registration leaves logins, provider settings, MCP servers, SSH and T3 Code unchanged.

### Using a single account

You can keep one account and stay in the default `~/.claude` and `~/.codex` homes. Registered projects, shared notes and handoffs work there too. A separate personal home only splits settings, skills and session history.

oxrelay adds the rule that offers to enroll a new project to the personal homes only, because the default homes may belong to work. If yours are personal, finish `oxrelay init` first, then add this section to `~/.claude/CLAUDE.md` and `~/.codex/AGENTS.md` yourself. Do not add it to a home managed for work.

```md
## oxrelay project enrollment

- On the first request that involves real work in an open project, run `oxrelay project detect` at the project root, once per session. Skip it for quick questions. Do not scan other folders.
- If the result is `registered`, follow the project's own guide and say nothing about enrollment.
- If it is `unregistered`, ask once in chat whether this is a personal project the user wants to enroll. Show the exact root, the available brands and a no-brand option. Never infer ownership or brand from the folder name.
- Skip work projects without asking. If the user declines or detection fails, do not register the folder or read shared notes.
- When the user agrees, run `oxrelay project onboard --dry-run` at that root, adding `--brand` only for a brand the user confirmed. Show the plan. Run it with `--yes` instead of `--dry-run` only after the user approves that plan.
- This rule never allows saving a handoff or other shared note without the user's approval.
```

## Manage a skill

Supply a trusted local directory containing a UTF-8 `SKILL.md` with YAML front matter. See [the example](examples/review-notes/SKILL.md). The required `name` determines the installed directory. Use 1–64 lowercase ASCII letters, digits and single hyphens. Include a nonempty `description`.

```sh
oxrelay skill add ./examples/review-notes --profile personal --target both --dry-run
oxrelay skill add ./examples/review-notes --profile personal --target both
oxrelay skill update ./examples/review-notes --profile personal --target claude
oxrelay skill remove review-notes --profile personal --target codex
oxrelay doctor --profile personal
oxrelay history
oxrelay rollback <id> --dry-run
oxrelay rollback <id>
```

- Omit the profile or target for interactive selection. The final prompt defaults to cancel. In scripts, provide both flags and either `--dry-run` or `--yes`.
- `both` installs independent copies. Edit the source and use `update` to distribute a new revision. Changes never propagate automatically. Add skips identical copies and rejects conflicting ones. Update and remove require the skill to exist on all requested targets.
- `doctor` defaults to the personal profile. It checks skill trees and compares same-name copies. Linked entries are reported and skipped. Other profiles support inspection only.
- For project operations run `history --project` and `rollback <id> --project` from the same directory.

## Recovery and limits

Profiles and transaction history live under `~/.oxrelay`, or under the directory supplied to `--home`. Project history is keyed by the canonical working directory. Backups stay local until you remove them manually. Keep this directory private. Undo newer changes first. Rollback checks the recorded file contents before moving either copy and preserves the displaced version. Empty parent directories can remain.

Changes use same-filesystem renames. Keep the state directory and targets on the same volume. A multi-directory operation can be interrupted. Inspect history and run rollback for the recorded ID if needed. Avoid concurrent external edits. The checks cover file names and contents, not permission-only edits or hostile filesystem races.

Only install reviewed skill directories. oxrelay rejects symlinks, Windows reparse points, special files and several common credential filenames. This is not a secret scanner. Other files, including hidden files and scripts, are copied. oxrelay never executes skill scripts during installation. Agents may execute them later.

Profiles organize files. They do not restrict OS access to workplace credentials or prevent providers from discovering global skills. Use a separate OS account or VM for stronger separation.

## Repository management

Run these commands from the exact registered Git root. The source of a sync must also be registered under the same profile. The community repository can stay private. Review each template before copying it into a public repository.

```sh
oxrelay repo init --dry-run
oxrelay repo audit
oxrelay repo sync --from ../community --dry-run
oxrelay repo sync --from ../community
oxrelay repo preflight
oxrelay repo hook --dry-run
```

Init supplies missing README, changelog and ignore files. Audit reports local files only. Sync copies contribution, security, conduct, PR and issue templates. Add `--funding` for support and funding files. By default existing files stay intact. With `--replace`, a differing file must match a clean, committed version. Use Git to review and restore any replacement. Each file is written separately, so review the working tree after interruptions.

Preflight checks tracked paths for common private filenames and checks Git diffs for whitespace errors. Hook installs a local pre-push check, including filenames in outgoing history. It requires oxrelay on PATH, the same registered home, and the default hooks directory. It refuses existing hooks. Remove the generated pre-push file to uninstall it. Review content for secrets separately.

## Optional personal Markdown storage

Without a configuration file, existing profile storage stays unchanged. To opt in, back up your context and registry first. Create ~/.ai-memory/projects.json as a JSON object mapping unique lowercase project slugs to exact root strings copied from the personal registry JSON files. The special name .github is also supported. Keep this index private. Both registration and a unique matching mapping are required. Add a mapping for each new project. Removing a registration still works if the index is missing.

Copy reviewed global notes into ~/.ai-memory/personal/, brand notes into brands/<brand>/ and project notes into projects/<slug>/ under the same root. Use lowercase Markdown filenames such as context.md. Copy numbered handoffs into projects/<slug>/handoffs/ and copy the latest one to HANDOFF.md. Numbered snapshots remain authoritative. The generated HANDOFF.md view refreshes on capture. If the view drifts, review any edits and restore the latest snapshot before capturing again.

Activate with this exact ~/.oxrelay/config.toml configuration. The personal profile supports the default root or a named ~/.ai-memory-NAME directory.

```toml
[memory]
backend = "markdown"
root = "~/.ai-memory"
profile = "personal"
```

Run `oxrelay privacy check` and `oxrelay handoff resume` from each registered root. Restart existing clients. To revert, move the config aside after preserving any new notes. No files are automatically synchronized between layouts. Local filesystem permissions still apply.

## Separate Codex logins

The default launch uses the profile's ordinary Codex home. Run the following commands to authenticate another account and use it for a session.

```sh
oxrelay run --profile personal --target codex --account second -- login
oxrelay run --profile personal --target codex --account second
```

The named home lives in `accounts/second` under the personal Codex directory. It starts with separate settings and skills. Account switching is explicit. oxrelay never copies credentials or changes a running provider. Both sessions can request the same registered project notes. OS credential stores and inherited settings can still affect authentication.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The integration tests use temporary directories. CI targets Windows, Linux and macOS. A matching version tag publishes native archives and SHA-256 checksums after all three jobs pass. See the [contributing guide](CONTRIBUTING.md) and [security policy](SECURITY.md).

## Contributing

Read the [contribution guide](CONTRIBUTING.md) and [code of conduct](CODE_OF_CONDUCT.md). Thanks to everyone who [contributes to oxrelay](https://github.com/oxcorp-id/oxrelay/graphs/contributors).

## Support

[Get help](SUPPORT.md) or support maintenance through [Ko-fi](https://ko-fi.com/ncholis) or [Saweria](https://saweria.co/ncholis).

## License

The software is available under the [MIT license](LICENSE).

## Trademarks and forks

Forks and commercial use are welcome. Give independent builds a distinct identity and clearly identify their maintainer. See the [branding policy](TRADEMARK.md).
