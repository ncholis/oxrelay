![oxrelay — Manage local skills across Claude Code and Codex](assets/banner.svg)

# oxrelay

[![CI](https://img.shields.io/github/actions/workflow/status/oxcorp-id/oxrelay/ci.yml?branch=main&style=flat&label=CI)](https://github.com/oxcorp-id/oxrelay/actions/workflows/ci.yml)
[![Rust 2024](https://img.shields.io/badge/rust-2024_edition-F74C00?style=flat)](https://doc.rust-lang.org/edition-guide/rust-2024/)
[![License MIT](https://img.shields.io/badge/license-MIT-E3A008?style=flat)](LICENSE)

Start a task in Claude Code and continue it in Codex, or the other way around. oxrelay keeps a short handoff on your computer that both assistants can read. You talk to your assistant, and it runs oxrelay for you.

[Quick start](#quick-start) · [Everyday use](#everyday-use) · [Reference](docs/reference.md) · [Security](SECURITY.md)

## From Codex to Claude Code

Codex saves the dashboard colors and the reference `OX-RELAY-7291`. In a new session, Claude Code retrieves both when asked to resume. The second prompt omits the reference.

![Animated replay of Codex saving a handoff and Claude Code recalling the graphite theme, ember accent and matching reference](assets/codex-to-claude.gif)

*Animated from two screenshots of a manual test in Indonesian. Typing and timing are illustrative. Icons from [LobeHub](https://lobehub.com/icons).*

## Quick start

Open a personal project that uses Git in Claude Code or Codex and paste this. You do not need Rust.

```text
Install oxrelay and set it up for this personal project. Ask me before each step.

1. Install it.
   Windows PowerShell: irm https://raw.githubusercontent.com/oxcorp-id/oxrelay/main/install.ps1 | iex
   macOS or Linux: curl -fsSL https://raw.githubusercontent.com/oxcorp-id/oxrelay/main/install.sh | sh
2. Show me the plan from: oxrelay init --project . --target both --preset lite --desktop --dry-run
   If oxrelay is not found, use the full path the installer printed.
3. After I approve the plan, run the same command with --yes instead of --dry-run.
```

Then restart the assistant and open a new session in the same folder, so it finds oxrelay and reads its new instructions.

The installer downloads the newest release for Windows, Apple Silicon Macs or 64-bit Intel and AMD Linux. It checks the SHA-256 file published with the release and puts one program in `~/.local/bin`. On Windows it also adds that folder to your user PATH. Read [install.ps1](install.ps1) or [install.sh](install.sh) before running it, or download an archive from [Releases](https://github.com/oxcorp-id/oxrelay/releases) yourself. With Rust, `cargo install oxrelay --version 2.0.0-rc.2 --locked` works too.

Setup lists every file before writing it. It does not copy accounts, passwords or chat history. Only use it for projects you own, not for your employer's code. Prefer a guided setup? Run `oxrelay` in a terminal.

## Everyday use

Say it in your own words and language. These are examples.

| When | Say |
| --- | --- |
| You finish a piece of work or want to switch | Save a handoff |
| You open the other assistant | Continue from the handoff |
| Claude Code reached its limit before you saved | Claude ran out, recover the handoff |

The assistant shows the handoff and saves it only after you approve. Your code stays in the project folder, so the other assistant sees uncommitted changes too. Use one assistant at a time in the same folder.

Recovery is newer than 2.0.0-rc.2, so it needs a build from this repository for now. It copies excerpts from the end of your Claude Code session. Do not use it after discussing confidential data. See [how recovery works](docs/reference.md#recover-after-claude-reaches-its-limit).

## What stays on your computer

oxrelay has no account, server or background process. Notes are plain Markdown files in `~/.ai-memory`. When an assistant reads a handoff, its provider receives that text, so keep passwords and client data out of it.

A project must be registered before its notes can be read. These rules organize files and do not isolate operating system access. See [recovery and limits](docs/reference.md#recovery-and-limits).

## More

oxrelay can also install and roll back skills, share brand notes between projects, and serve notes over MCP. All of it is optional and covered in the [reference](docs/reference.md).

If something looks wrong, ask your assistant to run `oxrelay doctor`.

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
