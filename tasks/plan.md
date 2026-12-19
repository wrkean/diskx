# Implementation Plan: diskx v1

## Overview

Build the diskx MVP from `SPEC.md`: scan a directory into an arena tree with
Unix disk-usage semantics, lay it out as an aspect-corrected squarified
treemap, render it with Ratatui, navigate spatially and drill in/out, delete
with confirmation on a frozen layout, and support quit-and-cd via `--cwd-file`.

## Architecture Decisions

- **Arena tree** (`src/tree.rs`): `Vec<Node>` with indices; directory sizes
  propagate from children; deletion marks nodes and subtracts from ancestors.
- **Disk usage semantics** (`src/scan.rs`): `metadata.blocks() * 512`, hardlink
  dedupe by `(dev, ino)`, no symlink following, skip other devices, count
  unreadable entries instead of failing.
- **Pure layout** (`src/layout.rs`): squarify in physical coordinates with
  `CELL_ASPECT = 2.0`, shared-edge rounding, tiny-item collapse into synthetic
  selectable groups. No terminal/fs dependency.
- **Pure spatial navigation** (`src/nav.rs`): centers + weighted directional
  scoring; no terminal/fs dependency.
- **Input boundary** (`src/input.rs`): raw key events map to `Action`.
- **Single recompute point**: app state recomputes layout only on drill, up,
  resize, refresh, or tiny-group entry, never after delete.
- **Terminal guard** (`src/main.rs`): RAII restore on normal/error exit plus
  panic hook restoring raw/alternate-screen state before panic output.

## Task List

### Phase 1: Foundation

- [ ] Task 1: Dependencies and scan/tree core (`src/tree.rs`, `src/scan.rs`)
- [ ] Task 2: Pure layout algorithm (`src/layout.rs`)
- [ ] Task 3: Pure spatial navigation (`src/nav.rs`)

### Checkpoint: Foundation
- [ ] `cargo test` passes; scan/layout/nav acceptance tests green

### Phase 2: TUI and interaction

- [ ] Task 4: Input mapping and app/UI static rendering (`src/input.rs`, `src/ui.rs`, `src/main.rs`)
- [ ] Task 5: Drill/up, selection restoration, navigation wiring
- [ ] Task 6: Delete confirmation, deletion, frozen layout, error reporting
- [ ] Task 7: `--cwd-file` quit-and-cd, header/footer/status polish, resize

### Checkpoint: Core Features
- [ ] App builds, manual TUI checks pass, delete/cwd behavior verified

### Phase 3: Polish and hardening

- [ ] Task 8: Scan progress indicator, unreadable count, README docs, final verification

### Checkpoint: Complete
- [ ] `cargo fmt --check`, clippy `-D warnings`, `cargo test` pass
- [ ] Manual check at multiple terminal sizes and real directory
- [ ] README documents usage/keymap/shell function; deferred ideas in `TODO.md`

## Risks and Mitigations

| Risk | Impact | Mitigation |
|---|---|---|
| Ratatui 0.30 API differs from older docs | Med | Inspect installed crate examples/source before writing UI |
| Squarify cell rounding creates gaps/overlaps | High | Shared-edge coordinate rounding + tiling unit tests |
| Delete path traversal/following symlinks unsafe | High | Resolve path from arena, reject root/outside/`/`, use `remove_file`/`remove_dir_all` without following links; temp-dir tests only |
| Frozen layout indexes stale after delete | Med | Keep arena nodes in place, `deleted` flag, skip in nav/draw labels, retain layout entries |
| Spatial navigation feels wrong on irregular layouts | Med | Pure tests with irregular rects; tune weighted perpendicular score constant |

## Open Questions

None blocking; confirmed defaults recorded in `SPEC.md`.
