# Changelog

Notable changes to `diskx`. The format follows
[Keep a Changelog](https://keepachangelog.com/) and the project uses semantic
versioning.

## 0.2.0 - 2026-12-20

### Added

- Configurable keymap via `config.toml`, created with defaults on first run
  (`--config` overrides the path). Values accept a single key string or a list;
  `[]` disables an action. Invalid configuration falls back to defaults with a
  notice.
- Help pane (`?`) generated from the active keymap, plus fixed keys. The footer
  is now a single status line.
- `/` filters the currently listed rows; `Enter` keeps the filter and `Esc`
  clears it. The filter is cleared when entering or leaving a directory.

### Fixed

- Closing a modal no longer leaves border artifacts behind.

## 0.1.0 - 2026-12-20

### Added

- Size-sorted disk usage list with proportional bars, Nerd Font type icons,
  percentage and human-readable size per row.
- Recursive `tree`-style inline expansion, directory entry, and navigation that
  can walk above the initial scan root by rescanning the parent.
- Optional zoxide jump (`z`) over the existing zoxide database in frecency
  order, with component-aware fuzzy matching and rescanning for directories
  outside the current tree.
- Safe delete with a confirmation modal, scan progress, unreadable-entry
  reporting, and `--cwd-file` quit-and-cd.
- Prebuilt binaries for Linux x86_64/arm64 and macOS Apple Silicon/Intel.
