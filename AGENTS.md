# diskx

## Project

`diskx`: keyboard-driven TUI disk usage analyzer in Rust + Ratatui. Target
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
- `src/input.rs`: key events to `Action` and keymap lookup
- `src/app.rs`: sorted list rows, inline expansion, selection, delete state,
  zoxide picker
- `src/config.rs`: `config.toml` defaults, loading, and keymap parsing
- `src/zoxide.rs`: optional zoxide directory list and path-to-node resolution
- `src/ui.rs`: Ratatui rendering (list/bars, header, footer, modal, progress)
- `SPEC.md`: living specification
- `tasks/`: implementation plan and checklist

## Conventions

- Tunables are named constants; keep selection/list invariants in `App`.
- Filesystem errors in scans/deletes are reported, never fatal.
- New behavior needs tests; app/input/UI tests use in-memory trees, and
  scan/delete tests use `tempfile` directories only.

## Boundaries

- Do not add mouse, Windows, remote, history/cache, undo/trash, or file-type
  coloring; record deferred ideas in `TODO.md`. Configuration is limited to the
  keymap in `config.toml`.
- Never test deletion on real user paths.
- Ask before adding dependencies beyond the stack in `SPEC.md`.
- Do not commit secrets or print the `--cwd-file` path to stdout.
