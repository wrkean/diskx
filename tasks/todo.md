# diskx Tasks (usage-list revamp)

- [x] Task 1: Sorted list rows and inline expansion state (`src/app.rs`)
  - Acceptance: rows sorted by size descending; `Enter` enters a directory;
    `l` recursively toggles child rows at any depth; `h`/`Backspace` goes to
    real parent and restores selection; deleted rows disappear and totals
    update.
  - Verify: `cargo test app`
  - Files: `src/app.rs`, `src/tree.rs`

- [x] Task 2: List navigation keymap (`src/input.rs`)
  - Acceptance: `j`/`k` next/prev, `l` expand, `Enter` enter, `h`/arrows/
    Backspace/`u` up, `g`/`G` first/last, `d` delete modal, `Q`/`q` quit.
  - Verify: `cargo test input`
  - Files: `src/input.rs`

- [x] Task 3: Usage-list UI (`src/ui.rs`)
  - Acceptance: header path/total; rows show marker/name, bar, percentage,
    size; expanded children use `├─`/`└─`; scrolling keeps selection visible;
    empty state, status/error line, key hint, delete modal, scan progress.
  - Verify: `cargo test ui`; manual `cargo run -- <dir>`
  - Files: `src/ui.rs`, `src/main.rs`

- [x] Task 4: Tests and docs update
  - Acceptance: app/input/UI/scan/tree tests pass; README documents keymap and
    shell wrapper; SPEC/TODO/AGENTS match usage-list behavior.
  - Verify: `cargo test`

- [x] Task 5: Final verification and manual checks
  - Acceptance: fmt/clippy/tests clean; manual list navigation, inline expand,
    enter/up, delete modal, resize, and `--cwd-file` checked on temp dirs.
  - Verify: `cargo fmt --check`,
    `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`
