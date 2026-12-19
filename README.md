![oxrelay — Manage local skills across Claude Code and Codex](assets/banner.svg)

# oxrelay

[![CI](https://img.shields.io/github/actions/workflow/status/ncholis/oxrelay/ci.yml?branch=main&style=flat&label=CI)](https://github.com/ncholis/oxrelay/actions/workflows/ci.yml)
[![Rust 2024](https://img.shields.io/badge/rust-2024_edition-F74C00?style=flat)](https://doc.rust-lang.org/edition-guide/rust-2024/)
[![License MIT](https://img.shields.io/badge/license-MIT-E3A008?style=flat)](LICENSE)

Switch between Claude Code and Codex without copying entire provider homes. Preview a skill installation, roll it back by transaction ID, or resume a task using notes you reviewed.

[Quick start](#quick-start) · [Profiles](#profiles) · [Handoffs](#project-memory-and-handoffs) · [Security](SECURITY.md)

## Quick start

From a checkout with stable Rust, preview personal setup without writing provider settings.

```sh
cargo run --locked -- setup --profile personal --dry-run
```

Local commands need no provider account. Public GitHub downloads require Git on PATH. Profiles select directories and do not isolate OS permissions.

![Terminal demo of a personal handoff and a privacy audit](assets/demo.gif)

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

Claude Code and Codex can read the same reviewed Markdown by running the CLI in the same registered folder with the same oxrelay home. Use `oxrelay handoff resume` for the complete context or the optional MCP server for individual notes.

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
- **Brand** shares notes across roots registered with the same profile and brand. **Global** shares them across every registered root in that profile.
- `project list` shows the registry. `project remove` revokes the current registration. Notes remain on disk and become accessible again if the same path and profile are registered. Remove the registration before reusing a directory for another project.
- `work` is excluded from context commands. Register only trusted personal projects. A profile label cannot identify employer data or enforce OS access controls.
- Both add and Claude import accept one explicit UTF-8 Markdown file up to 256 KiB inside the registered root. Import copies the selected document verbatim, including front matter. It never locates provider homes or reads transcripts automatically. Use a reviewed extract. Notes are create-only, so use a new name for a revision. Export writes the selected note to stdout.
- Writes preview the full document and ask before saving. Use `--dry-run` for preview only or `--yes` in trusted scripts. Previews are visible in terminal logs. The credential checks are heuristic and can miss secrets or flag harmless text. Audit checks stored, visible documents without printing their bodies.
- The registry and plain-text notes live under `~/.oxrelay/registry` and `~/.oxrelay/context`. Use the same `--home` for every command in a simulation. Skill rollback does not apply to notes.

## Profiles

`oxrelay init` lists top-level skill directories and custom agent filenames without changing anything. It looks at the default, personal and registered roots, plus the global `~/.agents` directory. Use `oxrelay skill list --profile personal` to limit discovery to two specific roots.

| Profile | Claude Code skills | Codex skills |
| --- | --- | --- |
| personal | ~/.claude-personal/skills | ~/.codex-personal/skills |
| work | ~/.claude/skills | ~/.codex/skills |
| other named profile | ~/.claude-NAME/skills | ~/.codex-NAME/skills |
| project | .claude/skills | .agents/skills |

Register a named profile once with `oxrelay profile create personal`. Use `oxrelay profile list` to see both paths. The reserved name `work` selects the existing default homes and requires explicit registration before modification. The built-in `project` target uses the current directory, so start at the intended repository root. Project files may be tracked by Git.

Set the provider's `CLAUDE_CONFIG_DIR` or `CODEX_HOME` separately to match the printed home. Verify discovery in the actual client. Provider versions, user-wide skills and repository settings can affect what loads. Profile registration leaves logins, provider settings, MCP servers, SSH and T3 Code unchanged.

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
- `doctor` reads skill trees, compares same-name copies and exits nonzero on findings. An unscoped scan can also flag intentional differences across profiles. Linked entries are reported and skipped.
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

Read the [contribution guide](CONTRIBUTING.md) and [code of conduct](CODE_OF_CONDUCT.md). Thanks to everyone who [contributes to oxrelay](https://github.com/ncholis/oxrelay/graphs/contributors).

## Support

[Get help](SUPPORT.md) or support maintenance through [Ko-fi](https://ko-fi.com/ncholis) or [Saweria](https://saweria.co/ncholis).

## License

The software is available under the [MIT license](LICENSE).

## Trademarks and forks

Forks and commercial use are welcome. Give independent builds a distinct identity and clearly identify their maintainer. See the [branding policy](TRADEMARK.md).
