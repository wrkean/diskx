# Spec: `diskx` — keyboard-driven TUI disk usage analyzer

## Objective

Build a personal-use, terminal-first disk usage analyzer in Rust + Ratatui that
lets the user scan a directory, see what consumes space in a simple sorted usage
list with bars, enter or inline-expand directories, delete files/directories
with confirmation, and quit with an option to `cd` the parent shell to the
directory being viewed.

Success means large disk consumers are obvious at a glance, navigation is
linear and predictable from the keyboard, and unwanted data can be removed
without leaving the terminal.

### Constraints

- Keyboard-only input for v1.
- Rust + Ratatui/Crossterm, rendered in a normal character grid.
- Linux and macOS only; Unix filesystem semantics via `std::os::unix`.
- Personal daily-driver tool, not a feature-parity clone of ncdu/gdu.

### Non-goals (v1)

Do not build:

- Mouse support (keep input separable behind `Action`).
- Windows support, remote/network scanning.
- Scan history, caching, or scan diffs.
- A general configuration system beyond keymap customization in v1.
- File-type coloring.
- Undo or trash for deletions.
- A subshell/"open shell here" key; `--cwd-file` is the handoff mechanism.

If an extra idea comes up, record it in `TODO.md` rather than implementing it.

## Tech Stack

- Rust 2024 edition (rustc/cargo 1.99.1).
- `ratatui` 0.30.x and `crossterm` 0.29.x for TUI/input.
- `clap` 4.x (derive) for CLI arguments.
- `anyhow` 1.x for application errors.
- `std::fs::read_dir` recursion for scanning.
- `tempfile` 3.x for tests only.
- Pin exact compatible versions in `Cargo.toml`/`Cargo.lock`.

## Commands

```bash
cargo build
cargo run -- [PATH] [--cwd-file FILE]
cargo test
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --check
```

CLI contract: `diskx [PATH] [--cwd-file FILE] [--config FILE]`. `PATH` defaults
to `.`; `--config` defaults to `$XDG_CONFIG_HOME/diskx/config.toml` or
`~/.config/diskx/config.toml`.

## Project Structure

```
Cargo.toml / Cargo.lock   → dependencies and pinned versions
README.md                 → usage, keymap, shell function, behavior notes
SPEC.md                   → this living specification
TODO.md                   → deferred ideas only
src/
  main.rs                 → arg parsing, terminal setup/teardown, event loop
  scan.rs                 → filesystem walk → arena tree, size semantics, progress
  tree.rs                 → Node, arena, deletion, ancestor size propagation
  input.rs                → key events → Action enum, keymap lookup
  app.rs                  → sorted list rows, expansion, selection, delete state
  config.rs               → config.toml defaults, loading, keymap parsing
  zoxide.rs               → optional zoxide directory list and path resolution
  ui.rs                   → Ratatui rendering (list/bars, status, modal, progress)
```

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

Deleting a node sets `deleted = true` and subtracts its size from every
ancestor. Deleted nodes are filtered from the visible list.

### Size semantics

- Disk usage: `metadata.blocks() * 512` using `MetadataExt`.
- Hardlinks: count each `(dev, ino)` once via `HashSet<(u64, u64)>`.
- Symlinks: never follow; count the link itself, not its target.
- Mounts: do not cross filesystem boundaries; compare entry `dev` with the scan
  root `dev` and skip directories on a different device.
- Permission/read errors: skip the entry, increment the unreadable count, and
  report `N entries unreadable` in the status area. Never crash.
- Directory sizes are the sum of their counted children.

### List view and rendering

- Header: current directory path and total size of the current directory.
- Body: one row per visible item, sorted by size descending (ties by node id):
  - A Nerd Font type icon (folder open/closed for directories, extension-based
    icons for files with a generic fallback), optional marker/indent, name
    (directories suffixed with `/`), usage bar, percentage of the current
    directory total, and human-readable size.
  - Top-level directories show `▸` when collapsed and `▾` when expanded.
  - Expanded directories recursively show their children directly below with
    `├─` / `└─` tree connectors and indentation per depth, like `tree`.
  - Usage bars use `█` for filled and `░` for empty and are proportional to the
    current directory total. Bars are omitted on narrow terminals.
  - Selected row has a distinct highlighted style. Rows scroll to keep the
    selected row visible.
  - Empty directory shows `(empty directory)`.
- Footer:
  - Status line: selected item's full path, size, and percentage of current
    directory; delete errors/notices; unreadable count when nonzero.
- Help pane toggled with `?`: lists the active keymap (so it follows
  `config.toml`) plus fixed keys; any key closes it.
- During scan: progress indicator with item count and unreadable count.
- Delete prompt: modal showing full path, file/directory type, and size.

### Navigation and input

Keep raw key handling in `input.rs`, mapping key events to an `Action` enum.
The rest of the app sees only `Action`; later mouse support can produce the
same actions.

Default keymap:

| Key | Action |
|---|---|
| `j` / `Down` | Select next row |
| `k` / `Up` | Select previous row |
| `l` / `Right` | Expand or collapse selected directory inline (recursively) |
| `Enter` | Enter selected directory (files do nothing) |
| `h` / `Left` / `Backspace` / `u` | Go up to parent directory (rescan parent at the scan root) |
| `g` / `G` | Select first / last visible row |
| `/` | Filter the current list (type to narrow, `Enter` keeps, `Esc` clears) |
| `?` | Toggle the help pane (lists the active keymap and fixed keys) |
| `z` | Open optional zoxide jump picker (requires the `zoxide` binary) |
| `d` | Delete selected item (opens confirmation) |
| `y` / any other key in modal | Confirm / cancel delete prompt |
| `Q` | Quit and cd to current directory (writes `--cwd-file` if given) |
| `q` / `Esc` | Quit without cd (writes nothing) |

The normal-mode bindings above (except `q`, `Esc`, `Q`) are configurable; see
Configuration below.

Details:

- `j`/`k` move linearly through visible rows and stop at the ends. `g`/`G` jump
  to the first/last visible row (largest/smallest visible item).
- `/` starts filtering the currently listed rows (including expanded children).
  The query fuzzy-matches each row's path with component-aware keywords;
  printable keys edit the query, `Backspace` deletes, `Enter` keeps the filter,
  and `Esc` clears it. While a filter is active, rows are narrowed and selection
  falls back to the first match. Entering or leaving a directory clears the
  filter.
- `z` opens an optional zoxide picker over the user's existing database
  (`zoxide query -l`) in zoxide's frecency order. Typing filters with fuzzy,
  component-aware keywords: each token must match as a subsequence inside one
  path component, and tokens match components in order (`proj ap` can match
  `.../projects/alpha`). `↑`/`↓`/`Tab` move the highlight, `Enter` jumps, and
  `Esc` cancels. Choosing a directory inside the scanned tree navigates to it;
  choosing one outside requests a rescan of that directory as the new root.
  If zoxide is missing or the list is empty, a notice is shown and nothing
  changes. The picker is modal: printable keys edit the query instead of
  triggering normal actions.
- `l` toggles expansion for any selected directory row at any depth, showing or
  hiding its subtree recursively. Expansion on files is a no-op. Collapsing a
  nested directory hides its subtree; collapsing keeps selection valid.
- `Enter` on a directory makes it the current view, clears inline expansion,
  and selects its first row. `Enter` on a file is a no-op.
- Going up uses the directory's real parent, clears inline expansion, and
  restores selection to the directory just left. At the scan root, `h`/
  `Backspace` rescans the filesystem parent as the new root and selects the
  directory that was left (so repeated `h` walks to `/`); at `/` it is a no-op.
- On startup the current directory is the scan root and the largest item is
  selected.

### Configuration

- Config file: `$XDG_CONFIG_HOME/diskx/config.toml`, falling back to
  `~/.config/diskx/config.toml` on Linux and macOS; `--config FILE` overrides.
- On first startup, if the file does not exist, create it (and parent
  directories) containing the default keymap with comments. Never overwrite an
  existing file.
- Schema: one `[keymap]` table. Each entry maps an action name (`next`,
  `previous`, `expand`, `enter`, `up`, `first`, `last`, `delete`, `zoxide`) to
  either a single key string or an array of key strings; `[]` disables the
  action. Specified actions replace their entire default binding list;
  unspecified actions keep defaults.
- Key names: a single character (case-sensitive, including `" "`) or a
  case-insensitive named key: `Enter`, `Esc`, `Backspace`, `Tab`, `Space`, `Up`,
  `Down`, `Left`, `Right`, `Home`, `End`, `PageUp`, `PageDown`, `Delete`,
  `Insert`, `F1`–`F12`.
- `q`, `Esc`, `Q`, `/`, `?`, and the delete-confirmation `y` are fixed and
  cannot be rebound; the zoxide picker's editing keys are also fixed.
- Invalid TOML, unknown settings/actions, unknown key names, reserved keys, and
  duplicate keys across actions must not abort the app: use the default keymap
  and show a notice in the status line. Read/write errors behave the same way.

### Delete

- `d` opens a modal showing full path, file/directory type, and size.
- Require explicit lowercase `y`; any other key (including `n`/`Esc`) cancels.
- Use `std::fs::remove_file` for files and symlinks; `remove_dir_all` for
  directories. Never follow symlinks while deleting.
- Refuse to delete the scan root, refuse anything outside the scanned tree, and
  never delete `/`.
- On success: mark node deleted, subtract its size from all ancestors, remove
  its row (and any expanded children), update totals, and select the next row
  at the same position (or the last remaining row).
- On failure (e.g. permission denied): leave node and totals unchanged, show
  error in status line, do not crash.
- No undo or trash; confirmation is the safety net.

### Quit and cd (`--cwd-file`)

- With `--cwd-file FILE` and `Q`: write the absolute path of the currently viewed
  directory to `FILE` (no trailing newline needed), then exit.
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
Resize redraws the list from the current frame area.

## Code Style

Rust 2024 edition, `cargo fmt`, small focused modules, explicit types at module
boundaries, `anyhow::Result` in application/IO paths, named constants instead
of magic numbers. Comments only for non-obvious invariants.

## Testing Strategy

- Unit-test `app.rs` with synthetic in-memory trees: sorting/selection,
  next/previous/first/last bounds, inline expand/collapse, entering/up and
  selection restoration, delete modal cancel/confirm/failure, expanded
  directory deletion, quit outcomes.
- Unit-test `input.rs` for all navigation/command keys, delete modal behavior,
  key releases, and unbound keys.
- Unit-test `ui.rs` with Ratatui `TestBackend`: header/status, rows and bars,
  expanded tree connectors, scrolling, empty state, delete modal, scan progress.
- Integration-test `scan.rs`/`tree.rs` with `tempfile` directories only:
  files, nested dirs, hardlink dedupe, symlink handling, unreadable entries,
  ancestor updates, deletion safety.
- Never run delete tests against real user paths; temp directories only.
- Always run `cargo fmt --check`,
  `cargo clippy --all-targets --all-features -- -D warnings`, and `cargo test`
  before commits.

## Boundaries

- Always: run tests/lint before commits; validate deletion safety (scan
  root/outside tree/`/`); restore terminal state on all exits and panics; tests
  touch temp dirs only for filesystem operations.
- Ask first: adding dependencies beyond the listed stack, schema/CLI contract
  changes, deleting/changing user data outside temp test fixtures, weakening
  tests or lint rules.
- Never: support Windows in v1, add mouse/remote/history features,
  follow symlinks during scan/delete, print `--cwd-file` path to stdout, commit
  secrets, test deletion on real user paths.

## Success Criteria

- `diskx [PATH] [--cwd-file FILE]` runs and scans `PATH` (default `.`) with a
  progress indicator.
- List rows are sorted by size descending and show name, bar, percentage, and
  size.
- `j`/`k` linear selection, `g`/`G` first/last, `l` tree-style inline
  expansion, `Enter` directory entry, `h`/`Backspace` up with selection
  restoration all work and scroll correctly.
- Status line shows selected full path, size, percentage of current directory;
  header shows current path and total size; unreadable count and errors surface.
- `d` opens confirmation modal; `y` deletes safely; row disappears and totals
  update; failures leave tree intact and report error.
- `Q` writes absolute current directory path to `--cwd-file` if given; `q`/`Esc`
  writes nothing; path never printed to stdout.
- Terminal restores cleanly on exit, error, panic, and handles resize.
- README documents usage/keymap/shell function; deferred ideas live in
  `TODO.md` only.

## Confirmations

Confirmed by user:

1. Revamp to a size-sorted usage list with percentage bars instead of a
   treemap.
2. Navigation: `Enter` enters a directory (its contents become the first-level
   rows); `l` expands directories inline recursively like `tree`; `j`/`k` move
   linearly; `h`/`Backspace` go up.
3. `Q` is quit-and-cd.
4. Hardlink-once / no-follow-symlink / no-cross-mount size semantics are
   approved defaults.
5. Binary/package name is `diskx`.
6. Rows show Nerd Font type icons (no file-type coloring).
7. Optional zoxide integration: `z` opens an in-app jump picker over
   zoxide-known directories inside the scanned tree; it is optional and
   documented as such.
