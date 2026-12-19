# diskx

A keyboard-driven TUI treemap disk analyzer built with Rust and Ratatui.

`diskx` scans a directory, renders its disk usage as a squarified treemap in the
terminal, and lets you navigate, inspect, and delete files without leaving the
keyboard.

## Requirements

- Linux or macOS
- Rust toolchain (edition 2024; tested with rustc 1.99.1)

## Build and run

```bash
cargo build --release
target/release/diskx [PATH] [--cwd-file FILE]

# or during development
cargo run -- [PATH] [--cwd-file FILE]
```

`PATH` defaults to `.`. `--cwd-file FILE` is used by the quit-and-cd flow below.

## Keymap

| Key | Action |
|---|---|
| `h` `j` `k` `l` (and arrows) | Move selection left / down / up / right spatially |
| `Enter` | Drill into the selected directory or `… N small items` block |
| `Backspace` (also `u`) | Go up one level |
| `g` / `G` | Select the largest / smallest block |
| `d` | Delete selected item (opens confirmation modal) |
| `y` / `n` (or `Esc`) | Confirm / cancel in the delete prompt; any non-`y` key cancels |
| `r` | Recompute the layout of the current view |
| `Q` | Quit and `cd` to the currently viewed directory (writes `--cwd-file`) |
| `q` / `Esc` | Quit without `cd` (leaves `--cwd-file` untouched) |

## Quit and cd

Add this shell function to your shell config:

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

Press `Q` after drilling into a directory to leave `diskx` and change the parent
shell to that directory. Plain `q`/`Esc` writes nothing. `diskx` never prints the
path to stdout; it only writes it to `--cwd-file`.

## Behavior notes

- **Disk usage:** sizes are `metadata.blocks() * 512`. Hardlinks are counted
  once per `(dev, ino)`, symlinks are not followed (only the link itself is
  counted), and directory trees do not cross filesystem/mount boundaries.
  Unreadable entries are skipped and reported as `N entries unreadable` in the
  status line.
- **Treemap:** squarified layout with a 2:1 cell-aspect correction and
  shared-edge rounding, so blocks tile the grid without gaps or overlaps. Color
  cycles by depth; labels show the name and human-readable size when space
  allows.
- **Small items:** items too small to display are merged into a selectable,
  enterable `… N small items` block. Entering it shows a treemap of just those
  items.
- **Deletion:** `d` opens a modal with the full path, file/directory type, and
  size. Only `y` confirms. Files and symlinks use `remove_file`; directories use
  `remove_dir_all`. The scan root, paths outside the scanned tree, and `/` are
  refused. After a successful delete the layout is frozen and the block becomes
  a hatched `░` gap with updated totals; the layout recomputes on drill, up,
  resize, or `r`.
- **Terminal hygiene:** alternate screen and raw mode are restored on normal
  exit, on error, and on panic; terminal resize recomputes the layout.

### Chosen defaults

- Vim-like navigation moves spatially between neighboring treemap blocks; use
  `Enter`/`Backspace` to drill in and out.
- `Q` is quit-and-cd.
- Hardlink/symlink/mount semantics are as described above.
- Binary/package name is `diskx`.

Deferred ideas are listed in `TODO.md`.

## Development

```bash
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

CI runs the same checks on push and pull requests.

## License

MIT
