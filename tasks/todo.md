# diskx v1 Tasks

## Phase 1: Foundation

- [x] Task 1: Dependencies and scan/tree core (`src/tree.rs`, `src/scan.rs`)
  - Acceptance: temp-dir test covers files, nested dirs, hardlink dedupe,
    symlink non-following, mount skip, unreadable skip; tree stores node sizes,
    children sorted descending, and tracks unreadable count.
  - Verify: `cargo test scan tree`
  - Files: `Cargo.toml`, `src/tree.rs`, `src/scan.rs`, `src/main.rs`
- [x] Task 2: Pure layout algorithm (`src/layout.rs`)
  - Acceptance: rectangles tile area exactly after shared-edge cell rounding
    (no overlaps/gaps, area sum); aspect correction gives wider-than-tall
    cell-space blocks for square physical blocks; tiny-item collapse produces
    one selectable synthetic group; lone-small and recursive collapse handled.
  - Verify: `cargo test layout`
  - Files: `src/layout.rs`, `src/main.rs`
- [x] Task 3: Pure spatial navigation (`src/nav.rs`)
  - Acceptance: directional scoring selects expected neighbors on irregular
    rects, ignores wrong direction/deleted/hidden blocks, no-candidate returns
    None.
  - Verify: `cargo test nav`
  - Files: `src/nav.rs`, `src/main.rs`

### Checkpoint: Foundation
- [x] `cargo test` passes; scan/layout/nav acceptance tests green

## Phase 2: TUI and interaction

- [x] Task 4: Input mapping and app/UI static rendering (`src/input.rs`, `src/ui.rs`, `src/main.rs`)
  - Acceptance: key events map to `Action`; UI renders bordered treemap with
    depth colors, labels, header path/size, footer status; `q` quits; resize
    recomputes layout.
  - Verify: `cargo test input`; manual `cargo run -- <dir>`
  - Files: `src/input.rs`, `src/ui.rs`, `src/main.rs`, `src/app.rs`
- [x] Task 5: Drill/up, selection restoration, navigation wiring
  - Acceptance: `hjkl`/arrows move spatially, `Enter` drills, `Backspace`/`u`
    goes up and restores prior selection, `g`/`G` select largest/smallest,
    synthetic small-items group is enterable.
  - Verify: app state tests + manual TUI
  - Files: `src/app.rs`, `src/main.rs`
- [x] Task 6: Delete confirmation, deletion, frozen layout, error reporting
  - Acceptance: `d` modal shows path/type/size; only `y` confirms; safe
    removal refuses root/outside/`/`; success marks node, updates ancestor
    sizes, moves selection, keeps frozen layout with hatched gap; failure
    leaves node and shows status error.
  - Verify: temp-dir tests for tree/delete/app; manual delete check
  - Files: `src/tree.rs`, `src/app.rs`, `src/ui.rs`
- [x] Task 7: `--cwd-file` quit-and-cd, header/footer/status polish, resize
  - Acceptance: `Q` writes absolute current directory path to file if given;
    `q`/`Esc` writes nothing; path never printed to stdout; resize recomputes.
  - Verify: app tests, manual shell wrapper check
  - Files: `src/main.rs`, `src/app.rs`, `src/ui.rs`

### Checkpoint: Core Features
- [x] App builds, manual TUI checks pass, delete/cwd behavior verified

## Phase 3: Polish and hardening

- [x] Task 8: Scan progress indicator, unreadable count, README docs, final verification
  - Acceptance: scan shows progress count; unreadable count in status area;
    README documents usage/keymap/shell function; TODO.md for deferred ideas;
    terminal restores on exit/error/panic.
  - Verify: `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`; manual run
  - Files: `src/scan.rs`, `src/app.rs`, `src/ui.rs`, `src/main.rs`, `README.md`, `TODO.md`

### Checkpoint: Complete
- [x] All acceptance criteria met and ready for review
