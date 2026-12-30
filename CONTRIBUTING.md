# Contributing to Mimiq

For anything bigger than a small fix, open an issue first, so we can agree on it before you write code.

## Build it

Mimiq is written in Rust with [GPUI](https://github.com/meetmimiq/gpui), the UI framework behind [Zed](https://zed.dev). Install [Rust](https://rustup.rs), then:

```bash
cargo run --release
```

Before sending a change, run:

```bash
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

[CLAUDE.md](CLAUDE.md) explains how the code is organized. In PowerShell 7, `installer/build.ps1` makes the installer, in
`target/installer`.

Before it was rewritten, the app was called Micropaste: it lives on in the git history, up to `v0.4.1`.

## The contributor agreement

Before your first pull request is merged, you need to accept the [CLA](CLA.md) by posting a comment on it:

> I have read the Mimiq CLA, version 1.0, and I accept it for all my contributions, past and future.

It's one page, please read it first: it says what you keep, and what you allow the project to do with your work.
If it isn't for you, bug reports and ideas are just as welcome.
