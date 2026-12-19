# Changelog

Notable changes to `diskx`. The format follows
[Keep a Changelog](https://keepachangelog.com/) and the project uses semantic
versioning.

## 0.2.0 - 2026-12-20

### Changed

- Replaced the treemap with a size-sorted usage list: each row shows a type
  icon, name, proportional bar, percentage of the current directory, and size.
- Navigation is tree-like: `j`/`k` move through rows, `l` expands directories
  recursively with `tree`-style connectors, `Enter` enters a directory, and
  `h`/`Backspace` goes up.
- Going up at the scan root now rescans the parent directory and restores
  selection to the directory you left.
- The footer is a single status line; key hints moved into a help pane.

### Added

- Nerd Font file-type icons with a generic fallback.
- Optional zoxide jump (`z`) using the existing zoxide database in frecency
  order, with component-aware fuzzy matching; jumping outside the current scan
  rescans that directory.
- Configurable keymap via `config.toml`, created with defaults on first run
  (`--config` overrides the path). Values accept a single key string or a list;
  `[]` disables an action. Invalid configuration falls back to defaults with a
  notice.
- Help pane (`?`) generated from the active keymap, plus fixed keys.
- `/` filters the currently listed rows; `Enter` keeps the filter and `Esc`
  clears it.

### Fixed

- Closing a modal no longer leaves border artifacts behind.
- Zoxide matches no longer scatter across unrelated path components and keep
  zoxide's ranking.

## 0.1.0 - 2026-12-20

### Added

- Initial release: treemap disk usage analyzer with Unix disk-usage semantics,
  spatial navigation, safe delete with confirmation, scan progress, and
  `--cwd-file` quit-and-cd.
