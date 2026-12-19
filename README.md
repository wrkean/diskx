# diskx

A keyboard-driven TUI disk usage analyzer built with Rust and Ratatui.

`diskx` scans a directory and shows its contents as a size-sorted usage list
with percentage bars. Directories can be entered or expanded inline
recursively like `tree`, and files/directories can be deleted without leaving
the keyboard.

## Requirements

- Linux or macOS
- A terminal font with Nerd Font glyphs for the file-type icons (plain ASCII
  still works, but icons may render as boxes without one)

## Install

### Prebuilt binaries

Download the archive for your platform from
[Releases](https://github.com/wrkean/diskx/releases):

| Platform | Asset |
|---|---|
| Linux x86_64 | `diskx-<version>-x86_64-unknown-linux-gnu.tar.gz` |
| Linux arm64 | `diskx-<version>-aarch64-unknown-linux-gnu.tar.gz` |
| macOS Apple Silicon | `diskx-<version>-aarch64-apple-darwin.tar.gz` |
| macOS Intel | `diskx-<version>-x86_64-apple-darwin.tar.gz` |

Each archive contains the `diskx` binary, `README.md`, and `LICENSE`. For
example, on Linux x86_64:

```bash
VERSION=0.2.0
TARGET=x86_64-unknown-linux-gnu
mkdir -p ~/.local/bin
curl -L -o diskx.tar.gz \
  "https://github.com/wrkean/diskx/releases/download/${VERSION}/diskx-${VERSION}-${TARGET}.tar.gz"
tar -xzf diskx.tar.gz
install -m755 diskx ~/.local/bin/diskx
rm -f diskx diskx.tar.gz README.md LICENSE
```

Make sure `~/.local/bin` is on your `PATH`. On macOS, replace `TARGET` with
`aarch64-apple-darwin` (Apple Silicon) or `x86_64-apple-darwin` (Intel), and
remove the quarantine attribute if Gatekeeper complains:

```bash
xattr -d com.apple.quarantine ~/.local/bin/diskx 2>/dev/null || true
```

### From source

Requires a recent stable Rust toolchain (edition 2024; tested with rustc
1.99.1), installed for example via [rustup](https://rustup.rs).

```bash
# install straight from GitHub into ~/.cargo/bin
cargo install --git https://github.com/wrkean/diskx

# or, from a checkout
git clone https://github.com/wrkean/diskx
cd diskx
cargo install --path .
cargo run --release -- .        # run without installing
```

`cargo build --release` leaves the binary at `target/release/diskx`.

## Usage

```bash
diskx [PATH] [--cwd-file FILE]

# or during development
cargo run -- [PATH] [--cwd-file FILE]
```

`PATH` defaults to `.`. `--cwd-file FILE` is used by the quit-and-cd flow below.

## Keymap

| Key | Action |
|---|---|
| `j` / `Down`, `k` / `Up` | Select next / previous row |
| `l` / `Right` | Expand or collapse the selected directory inline (recursively) |
| `Enter` | Enter the selected directory (files do nothing) |
| `h` / `Left` / `Backspace` (also `u`) | Go up one level; at the scan root, rescan the parent directory |
| `g` / `G` | Select first / last visible row |
| `/` | Filter the current list (type to narrow, `Enter` keeps, `Esc` clears) |
| `?` | Toggle the help pane (lists the active keymap) |
| `z` | Optional zoxide jump: pick from your zoxide database (type to filter, `↑`/`↓` choose, `Enter` jump, `Esc` cancel) |
| `d` | Delete selected item (opens confirmation modal) |
| `y` / `n` (or `Esc`) | Confirm / cancel in the delete prompt; any non-`y` key cancels |
| `Q` | Quit and `cd` to the currently viewed directory (writes `--cwd-file`) |
| `q` / `Esc` | Quit without `cd` (leaves `--cwd-file` untouched) |

## Configuration

On first startup `diskx` writes the default keybindings to
`$XDG_CONFIG_HOME/diskx/config.toml` (usually `~/.config/diskx/config.toml`).
Use `--config FILE` to read another file. `q`, `Esc`, `Q`, `/`, `?`, and the
delete confirmation `y` are fixed and cannot be rebound.

```toml
[keymap]
next = ["j", "Down"]
previous = ["k", "Up"]
expand = ["l", "Right"]
enter = "Enter"          # a single key can be a plain string
up = ["h", "Left", "Backspace", "u"]
first = ["g"]
last = ["G"]
delete = ["d"]
zoxide = ["z"]
# first = []             # [] disables an action
```

Each action replaces its whole default list; actions you do not mention keep
their defaults. Key names are a single character (`j`, `G`, `" "`) or one of
`Enter`, `Esc`, `Backspace`, `Tab`, `Space`, `Up`, `Down`, `Left`, `Right`,
`Home`, `End`, `PageUp`, `PageDown`, `Delete`, `Insert`, `F1`–`F12`. Invalid
entries fall back to the default keymap with a notice in the status line. The
help pane (`?`) is generated from the active keymap, so rebinding is reflected
there.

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

Press `Q` to leave `diskx` and change the parent shell to the directory being
viewed. Plain `q`/`Esc` writes nothing. `diskx` never prints the path to stdout;
it only writes it to `--cwd-file`.

## Optional: zoxide integration

If [`zoxide`](https://github.com/ajeetdsouza/zoxide) is installed (and on
`PATH`), press `z` inside `diskx` to jump to a directory from your existing
zoxide database. Entries come from `zoxide query -l` in zoxide's frecency order;
type to filter (keywords are fuzzy-matched within path components, so `proj ap`
can match `.../projects/alpha`), use `↑`/`↓` (or `Tab`) to choose, `Enter` to
jump, and `Esc` to cancel. Selecting a directory inside the current scan simply
navigates there; selecting one outside it rescans that directory and continues
from there (with the usual scan progress). `diskx` needs no Rust dependency for
this.

This integration is **optional**: without zoxide, pressing `z` shows a notice
and every other feature keeps working.

## Behavior notes

- **List view:** rows are sorted by size descending. Each row shows a Nerd Font
  type icon, an optional tree marker/indent, name, usage bar, percentage of the
  current directory, and human-readable size. Directories use folder icons
  (open when expanded), and files are matched by extension with a generic file
  fallback. The selected row is highlighted and the list scrolls to keep it
  visible.
- **Expand vs enter:** `l` toggles inline expansion for any directory row,
  recursively showing children indented with `├─`/`└─` tree connectors like
  `tree`. `Enter` makes the directory the current view so its children become
  the top-level rows. `h`/`Backspace` goes back up and selects the directory
  you left. At the scan root, going up rescans the filesystem parent and
  selects the directory you came from, so you can keep walking upward.
- **Disk usage:** sizes are `metadata.blocks() * 512`. Hardlinks are counted
  once per `(dev, ino)`, symlinks are not followed (only the link itself is
  counted), and directory trees do not cross filesystem/mount boundaries.
  Unreadable entries are skipped and reported as `N entries unreadable` in the
  status line.
- **Filtering:** `/` filters the rows currently listed (including expanded
  children) by fuzzy-matching the query against each item's path; `Enter` keeps
  the filter, `Esc` clears it. The filter is cleared when you enter or leave a
  directory.
- **Deletion:** `d` opens a modal with the full path, file/directory type, and
  size. Only `y` confirms. Files and symlinks use `remove_file`; directories use
  `remove_dir_all`. The scan root, paths outside the scanned tree, and `/` are
  refused. After a successful delete the row disappears, totals update, and
  selection moves to the next row (or the last remaining row). Failures leave
  the tree untouched and show an error in the status line.
- **Terminal hygiene:** alternate screen and raw mode are restored on normal
  exit, on error, and on panic; resize simply redraws the list.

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
