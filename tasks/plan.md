# Implementation Plan: diskx (usage-list revamp)

## Overview

Replace the treemap with a simpler size-sorted usage list with percentage bars
and tree-style navigation: `Enter` enters a directory, `l` expands a directory
inline one level (like `tree -L2`), `j`/`k` move linearly, and `h`/`Backspace`
go up. Keep scanning, safe delete, scan progress, and `--cwd-file` quit-and-cd.

## Architecture Decisions

- **Arena tree** (`src/tree.rs`): `Vec<Node>` with indices; directory sizes
  propagate from children; deletion marks nodes and subtracts from ancestors.
- **Disk usage semantics** (`src/scan.rs`): `metadata.blocks() * 512`, hardlink
  dedupe by `(dev, ino)`, no symlink following, skip other devices, count
  unreadable entries instead of failing.
- **List app state** (`src/app.rs`): current directory, expanded top-level
  directories, selected node id, delete prompt/notice; visible rows are built
  sorted by size descending with one inline expansion level.
- **Input boundary** (`src/input.rs`): raw key events map to `Action`.
- **Rendering** (`src/ui.rs`): header, usage rows with bars/percent/size,
  tree connectors, scrolling, footer status/hint, delete modal, scan progress.
- **Terminal guard** (`src/main.rs`): Ratatui init/restore plus panic hook;
  resize redraws from the current frame area.

## Task List

- [x] Task 1: Remove treemap layout/navigation modules and update app state to
  sorted list rows with inline expansion.
- [x] Task 2: Remap input to list navigation (`j/k`, `l`, `Enter`, `h`, `g/G`,
  `d`, `Q`, `q`).
- [x] Task 3: Rewrite UI as usage list with bars, tree connectors, scrolling,
  status/header, delete modal, and scan progress.
- [x] Task 4: Update tests, README, SPEC, TODO, and AGENTS for the revamp.
- [x] Task 5: Verify with `cargo fmt --check`,
  `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`, and
  manual TUI checks.

## Open Questions

None blocking.
