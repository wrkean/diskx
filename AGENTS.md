# AGENTS.md

## Project

`diskx`: keyboard-driven TUI treemap disk analyzer in Rust + Ratatui. Target
Linux and macOS only. See `SPEC.md` for the behavior contract and `tasks/` for
the active plan.

## Commands

- Run: `cargo run -- [PATH] [--cwd-file FILE]`
- Test: `cargo test`
- Lint: `cargo clippy --all-targets --all-features -- -D warnings`
- Format: `cargo fmt` / check: `cargo fmt --check`

## Layout

- `src/main.rs`: CLI args, terminal setup/teardown, event loop
- `src/scan.rs`: filesystem walk, disk-usage semantics, progress
- `src/tree.rs`: arena tree, ancestor size updates, deletion
- `src/layout.rs`: pure squarify + aspect correction + tiny-item collapse
- `src/nav.rs`: pure spatial selection
- `src/input.rs`: key events to `Action`
- `src/ui.rs`: Ratatui rendering
- `SPEC.md`: living specification
- `tasks/`: implementation plan and checklist

## Conventions

- `layout.rs` and `nav.rs` stay free of terminal/filesystem dependencies.
- Tunables are named constants; keep the recompute-layout call in one place.
- Filesystem errors in scans/deletes are reported, never fatal.
- New behavior needs tests; layout/nav unit tests are pure, scan/delete tests
  use `tempfile` directories only.

## Boundaries

- Do not add mouse, Windows, remote, history/cache, config, undo/trash, or
  file-type coloring in v1; record deferred ideas in `TODO.md`.
- Never test deletion on real user paths.
- Ask before adding dependencies beyond the stack in `SPEC.md`.
- Do not commit secrets or print the `--cwd-file` path to stdout.
