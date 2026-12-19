# Contributing to oxrelay

Use stable Rust, Git and a disposable home. Start with `cargo build --release --locked` and `pwsh -File examples/demo.ps1`. The demo uses temporary folders and bundled fixtures.

For a change to a write operation, test the preview, confirmation, failure and recovery paths. For context changes, test rejection from unregistered roots and the work profile. Use synthetic examples throughout.

Run these checks before opening a pull request.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Describe the user-visible change, systems tested and any migration steps. See [security reporting](SECURITY.md) for sensitive findings.
