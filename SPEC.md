# Spec: `diskx` — keyboard-driven TUI treemap disk analyzer

## Objective

Build a personal-use, terminal-first disk analyzer in Rust + Ratatui that lets the
user scan a directory, understand what consumes disk space at a glance through a
treemap, drill in and out, delete files/directories with confirmation, and quit
with an option to `cd` the parent shell to the directory being viewed.

Success means the user can find large disk consumers, navigate the tree and its
treemap entirely from the keyboard, and remove unwanted data without leaving the
terminal. The treemap should communicate the shape and relative sizes of disk
usage faster than a sorted list.

Constraints:

- Keyboard-only input for v1.
- Rust + Ratatui/Crossterm.
- Rendered in a normal character grid and readable there.
- Linux and macOS only; Unix filesystem semantics via `std::os::unix`.
- Personal daily-driver tool, not a feature-parity clone of ncdu/gdu.

### Non-goals (v1)

Do not build:

- Mouse support (keep input separable behind `Action` so it can be added later).
- Windows support.
- Remote/network scanning.
- Scan history, caching, or scan diffs.
- A config file; hardcode defaults as named constants.
- File-type coloring or half-block high-resolution rendering; color by depth only.
- Concentric rings or sunburst views; the view is a treemap.
- A subshell/"open shell here" key; `--cwd-file` is the handoff mechanism.
- Undo or trash for deletions.

If an extra idea comes up, record it in `TODO.md` rather than implementing it.

## Tech Stack

- Rust 2024 edition (toolchain available: rustc/cargo 1.99.1).
- `ratatui` (current stable: 0.30.x) and `crossterm` (current stable: 0.29.x)
  for the TUI and terminal/input handling.
- `clap` 4.x (derive) for CLI arguments.
- `anyhow` 1.x for application errors.
- Filesystem scanning with `std::fs::read_dir` recursion so traversal can be
  incremental and size semantics are explicit.
- `tempfile` 3.x for tests only.
- Pin exact compatible versions in `Cargo.toml`/`Cargo.lock`; verify the current
  Ratatui `Terminal`/`Frame`/backend API from installed docs before implementing.

## Commands

```bash
# Build
cargo build

# Run (PATH defaults to ".")
cargo run -- [PATH]
cargo run -- [PATH] --cwd-file FILE

# Test
cargo test

# Lint / format
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --check

# Format
cargo fmt
```

CLI contract: `diskx [PATH] [--cwd-file FILE]`. `PATH` defaults to `.`.

## Project Structure

```
Cargo.toml / Cargo.lock   → dependencies and pinned versions
README.md                 → usage, keymap, shell function, behavior notes
SPEC.md                   → this living specification
TODO.md                   → optional: deferred ideas only
src/
  main.rs                 → arg parsing, terminal setup/teardown, main loop
  scan.rs                 → filesystem walk → arena tree, size semantics, progress
  tree.rs                 → Node, arena, deletion, ancestor size propagation
  layout.rs               → pure squarify, aspect correction, tiny-item collapse
  nav.rs                  → pure spatial selection between rectangles
  input.rs                → key events → Action enum
  ui.rs                   → Ratatui rendering (treemap, header, footer, modal)
tests/                    → integration tests for scan/delete if not kept inline
```

`layout.rs` and `nav.rs` must not depend on terminal or filesystem APIs; they
operate on plain data so they can be unit-tested in isolation.

## Behavior Specification

### Data model

Arena tree of `Node` values indexed by `usize`:

```rust
struct Node {
    name: OsString,
    size: u64,                 // disk usage bytes; directories sum descendants
    is_dir: bool,
    parent: Option<usize>,
    children: Vec<usize>,      // sorted by size descending
    deleted: bool,
}
```

Deleting a node sets `deleted = true`, subtracts its size from every ancestor,
and leaves the node in place. Frozen layout depends on deleted nodes remaining
drawable as gaps. Keep path reconstruction/validation available from the arena.

### Size semantics

- Disk usage: `metadata.blocks() * 512` using `MetadataExt`.
- Hardlinks: count each `(dev, ino)` once via a `HashSet<(u64, u64)>`.
- Symlinks: never follow; count the link itself, not its target.
- Mounts: do not cross filesystem boundaries; compare entry `dev` with the scan
  root `dev` and skip directories on a different device.
- Permission/read errors: skip the entry, increment the unreadable count, and
  report `N entries unreadable` in the status area. Never crash.
- Directory sizes are the sum of their counted children.

### Layout algorithm

- Use squarify (Bruls, Huijsing, van Wijk): add children to a row along the
  shorter side of the remaining rectangle while the worst aspect ratio improves.
- Cell aspect correction constant `CELL_ASPECT: f64 = 2.0`:
  - physical width = columns
  - physical height = rows * `CELL_ASPECT`
  - run squarify in physical space, convert rectangles back to cells by dividing
    y and height by `CELL_ASPECT`.
- Round with shared edges: round each rectangle's left/right/top/bottom edge
  coordinates, then derive width and height from rounded edges, so adjacent
  blocks never overlap and never leave one-cell gaps.
- Tiny-item collapse with `MIN_BLOCK_W = 4`, `MIN_BLOCK_H = 2` cells:
  - Compute the minimum area fraction needed to reach that cell size.
  - Merge items below the threshold into one synthetic selectable, enterable
    block labeled `… N small items`, only when there are at least 2 such items
    (a lone small item stays itself).
  - Entering the synthetic group shows a treemap of just those items. Apply the
    threshold recursively if the merged group's own children are still tiny.
- Layout is frozen after a delete: only recompute on drill in, drill out,
  terminal resize, or explicit refresh (`r`). Keep the "recompute layout" call
  in one place.
- Layout is a pure function of visible items + available area + constants.

### Rendering

- Each block is a bordered rectangle using box-drawing via Ratatui
  `Block`/`Borders`.
- Color by depth using a small cycling palette; selected block gets a distinct
  highlighted border.
- Labels, based on interior dimensions:
  - Enough room for two lines: name on line 1, human-readable size on line 2.
  - One line: truncated name with `…`.
  - No room: no label (status line remains authoritative).
- Deleted blocks render as a hatched/dimmed gap (e.g. `░` fill), no label.
- Header: current directory path and total size.
- Footer: status line and a short key hint.
- Status line: selected item's full path, size, and percentage of current
  directory. Also surface unreadable count and delete errors.
- During scan, show a progress indicator with count of items scanned.

### Navigation and input

Keep raw key handling in `input.rs`, mapping key events to an `Action` enum
(`MoveLeft`, `MoveDown`, `MoveUp`, `MoveRight`, `Drill`, `Up`, `Delete`,
`SelectLargest`, `SelectSmallest`, `Refresh`, `QuitCd`, `Quit`, `Confirm`,
`Cancel`, etc.). The rest of the app sees only `Action`; later mouse support can
produce the same actions.

Default keymap:

| Key | Action |
|---|---|
| `h` `j` `k` `l` and arrows | Move selection left / down / up / right spatially |
| `Enter` | Drill into selected directory or "small items" block |
| `Backspace` (also `u`) | Go up one level |
| `g` / `G` | Select largest / smallest block |
| `d` | Delete selected item (opens confirmation) |
| `y` / `n` (or `Esc`) | Confirm / cancel in delete prompt |
| `r` | Recompute layout (rescan in the future if rescan exists) |
| `Q` | Quit and cd to current directory (writes `--cwd-file` if given) |
| `q` / `Esc` | Quit without cd (writes nothing) |

Spatial movement: from the selected rectangle's center, consider every visible,
non-deleted block whose center lies strictly in the requested direction. Score
candidates as `primary_axis_distance + 2.0 * perpendicular_offset`; pick the
lowest. If none, do nothing. Test on irregular layouts.

Drill/up: `Enter` enters a directory; `Backspace` goes up. Selection is restored
to the child/block that was active when returning up a level.

### Delete

- `d` opens a modal showing full path, file/directory type, and size.
- Require explicit `y`; any other key (including `n`/`Esc`) cancels.
- Use `std::fs::remove_file` for files and symlinks; `remove_dir_all` for
  directories. Never follow symlinks while deleting.
- Refuse to delete the scan root, refuse anything outside the scanned tree, and
  never delete `/`.
- On success: mark node deleted, subtract its size from all ancestors, move
  selection to the nearest remaining block, keep layout frozen (hatched gap),
  update displayed totals.
- On failure (e.g. permission denied): leave node alone, show error in status
  line, do not crash.
- No undo or trash; confirmation is the safety net.

### Quit and cd (`--cwd-file`)

- With `--cwd-file FILE` and `Q`: write the absolute path of the currently viewed
  directory to `FILE` (trailing newline not needed), then exit.
- With `q` or `Esc`: leave `FILE` untouched.
- Render UI to the terminal as usual; never print the path to stdout.

README must include the shell wrapper:

```bash
dx() {
  local tmp
  tmp="$(mktemp)"
  command diskx --cwd-file "$tmp" "$@"
  if [ -s "$tmp" ]; then
    cd "$(cat "$tmp")"
  fi
  rm -f "$tmp"
}
```

### Terminal hygiene

Enter alternate screen and raw mode on start. Restore both on normal exit, on
error, and on panic (panic hook restores terminal before printing panic).
Handle terminal resize by recomputing layout.

### Open-decision defaults

Isolate each behind a constant or single function and document in README/summary
so it is cheap to change:

1. Vim-like navigation default: `h j k l` move spatially among blocks;
   `Enter`/`Backspace` drill/up. (Alternative ranger/yazi style is a remap.)
2. Quit-and-cd key default: `Q`.
3. Size semantics defaults: hardlinks counted once, symlinks not followed,
   mount boundaries not crossed.
4. Binary/package name: `diskx` (single package/CLI name).

## Code Style

Rust 2024 edition, `cargo fmt` formatting, small focused modules, explicit
types at module boundaries, `anyhow::Result` in application/IO paths, pure
functions for layout/navigation, named constants instead of magic numbers.
Comments only for non-obvious invariants.

Example style:

```rust
pub const CELL_ASPECT: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    MoveLeft,
    MoveDown,
    MoveUp,
    MoveRight,
    Drill,
    Up,
    Delete,
    SelectLargest,
    SelectSmallest,
    Refresh,
    QuitCd,
    Quit,
}
```

## Testing Strategy

- Unit-test `layout.rs` heavily with synthetic items:
  - rectangles tile the area exactly after shared-edge cell rounding (areas sum
    to total, no overlaps, no gaps);
  - aspect correction gives wider-than-tall cell-space blocks for square physical
    blocks;
  - tiny-item collapse produces one synthetic group and handles the lone-small
    and recursive cases.
- Unit-test `nav.rs` with synthetic irregular rectangles for direction scoring,
  no-candidate behavior, and edge cases.
- Integration-test `scan.rs` and delete with `tempfile` directories only:
  - files, nested dirs, hardlink dedupe, symlink handling, unreadable entries
    skipped/counted;
  - deletion updates ancestor sizes, marks deleted, refuses root/outside tree,
    handles failures without crashing.
- Never run delete tests against real user paths; temp directories only.
- Manual TUI checks at several terminal sizes for readability/resizing, and a
  large real directory (e.g. home) for scan time/readability before v1 done.
- Always run `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`,
  and `cargo test` before commits.

## Boundaries

- Always: run tests/lint before commits; keep layout/nav pure; use named
  constants for tunables; validate deletion safety (scan root/outside tree/`/`);
  restore terminal state on all exits and panics; tests touch temp dirs only.
- Ask first: adding dependencies beyond the listed stack, schema/CLI contract
  changes, deleting/changing user data outside temp test fixtures, weakening
  tests or lint rules.
- Never: support Windows in v1, add mouse/remote/history/config features,
  follow symlinks during scan/delete, print `--cwd-file` path to stdout, commit
  secrets, test deletion on real user paths.

## Milestones and Acceptance

1. Scan to tree (`scan.rs`, `tree.rs`): temp-dir test with files, hardlink,
   symlink, nested dir; sizes and hardlink dedupe correct; unreadable skipped.
2. Layout pure functions (`layout.rs`): tiling/overlap/gap tests; aspect
   correction test; tiny-collapse test.
3. Static render: treemap with labels/status line; only `q` input; works at
   several sizes and resizing.
4. Navigation (`input.rs`, `nav.rs`): `hjkl` spatial movement sensible on
   irregular layouts; drill/up with selection restoration.
5. Delete: modal, deletion, ancestor size updates, frozen layout with hatched
   gap; temp-tree tests; manual check blocks don't move.
6. `--cwd-file`: shell wrapper manual check that `Q` changes directory and `q`
   does not.
7. Polish/hardening: scan progress, panic-safe terminal restore, unreadable
   count, README. Stretch only after everything is solid: background scan with
   incremental render as results arrive.

## Success Criteria

- `diskx [PATH] [--cwd-file FILE]` runs and scans `PATH` (default `.`) with a
  progress indicator.
- Treemap uses squarify + 2:1 cell-aspect correction, tiny-item collapse, depth
  colors, labels, and readable bordered blocks.
- Spatial `hjkl`/arrow selection, `Enter`/`Backspace` drill/up, `g`/`G` work.
- Status line shows selected full path, size, percentage of current directory;
  header shows current path and total size; unreadable count and errors surface.
- `d` opens confirmation modal; `y` deletes safely; layout remains frozen with
  hatched deleted gap and updated totals; failures leave node intact and report
  error.
- `Q` writes absolute current directory path to `--cwd-file` if given; `q`/`Esc`
  writes nothing; path never printed to stdout.
- Terminal restores cleanly on exit, error, panic, and handles resize.
- `cargo test` passes, `cargo clippy --all-targets --all-features -- -D warnings`
  is clean, `cargo fmt --check` passes, README documents usage/keymap/shell
  function, and deferred ideas live in `TODO.md` only.

## Confirmations

Confirmed by user:

1. Use spatial `hjkl` + `Enter`/`Backspace` navigation for now (evaluate after using it).
2. `Q` is quit-and-cd.
3. Hardlink-once / no-follow-symlink / no-cross-mount size semantics are approved
   as sensible defaults.
4. `diskx` is the final binary/package name.
