# Repository Guidelines

## Project Structure & Module Organization

This is a Rust 2024 crate named `lg`. The executable entry point is `src/main.rs`, which delegates to `lg::app::App`. Shared modules live under `src/`: `app.rs` coordinates runtime behavior, `git.rs` wraps Git operations, `state.rs` holds application state, `ui.rs` handles terminal rendering, and `config.rs` / `llm.rs` cover configuration and model integration. The model integration is split across `src/llm/`: `provider.rs` (which model answers and where that choice is saved), `prompt.rs`, `diff.rs` (patch excerpting), `stream.rs` (the chat request and its streamed response), `stats.rs` (what the server reported a request cost, and what it is doing right now), `think.rs` (separating reasoning from answer), and `reply.rs` (finalizing a raw reply). Panel-specific TUI code is grouped in `src/panel/`, with one file per panel such as `files.rs`, `commit.rs`, and `push.rs`. Embedded terminal sessions live in `src/session.rs` (the session registry) and `src/term/` (pty, key encoding, screen drawing), with `src/terrarium.rs` deriving the sandbox profile a worktree session runs under. The auxiliary harness binary is `src/bin/harness.rs`. Integration tests live in `tests/`.

## Build, Test, and Development Commands

Use the justfile for the standard workflow:

- `just check`: runs `cargo check --all-targets`.
- `just test`: runs `cargo test --all-targets`.
- `just clippy`: runs Clippy for all targets with warnings denied.
- `just fmt`: formats Rust code with `cargo fmt`.
- `just fmt-check`: verifies formatting without changing files.
- `just` (default recipe): runs check, tests, clippy, and formatting checks.
- `just harness`: runs the harness binary with `cargo run --bin harness`.
- `just release` and `just install`: build and install the optimized `lg` binary.
- `just publish`: run the checks, then build, sign, publish and install a release. Signing needs `~/.lg/release-key.pem`, the private half of `release-key.pub.pem`; an installed `lg` refuses updates signed with any other key.

## Coding Style & Naming Conventions

Follow idiomatic Rust and the repository's `rustfmt` defaults. Use four-space indentation, `snake_case` for functions and modules, `CamelCase` for types, and `SCREAMING_SNAKE_CASE` for constants. Keep UI panel logic in `src/panel/` and avoid mixing rendering, state mutation, and Git command logic in one module unless the existing pattern already does so.

## Testing Guidelines

Tests use Rust's built-in test framework plus `tempfile` for hermetic repositories. Add integration coverage under `tests/` for user-visible Git and TUI flows; name tests after the behavior being protected, for example `end_to_end_commit_flow` or `mm_file_appears_in_both_lists`. Run `just test` before submitting behavior changes, and run `just` before larger changes.

## Commit & Pull Request Guidelines

Commits follow Conventional Commits with a scope: `feat(scope): ...`, `fix(scope): ...`, `refactor(scope): ...`, for example `feat(github): show review threads with unresolved counts`. Keep the subject short, lowercase and imperative. Pull requests should describe the user-facing change, list verification commands run, link related issues, and include terminal screenshots or recordings for TUI layout changes.

## Agent-Specific Instructions

Do not edit generated build output in `target/`. Preserve the managed Terrarium guidance in `CLAUDE.md`. Treat compiler warnings and Clippy findings as blockers.
