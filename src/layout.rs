use std::cmp::Ordering;

pub const CELL_ASPECT: f64 = 2.0;
pub const MIN_BLOCK_W: u16 = 4;
pub const MIN_BLOCK_H: u16 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellRect {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

impl CellRect {
    pub fn center(&self) -> (f64, f64) {
        (
            self.x as f64 + self.w as f64 / 2.0,
            self.y as f64 + self.h as f64 / 2.0,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum LayoutKey {
    Node(usize),
    SmallGroup(Vec<usize>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutItem {
    pub key: LayoutKey,
    pub size: u64,
    pub deleted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    pub key: LayoutKey,
    pub size: u64,
    pub rect: CellRect,
}

#[derive(Debug, Clone, Copy)]
struct PhysRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

#[derive(Debug, Clone)]
struct Weighted {
    key: LayoutKey,
    size: u64,
    area: f64,
}

fn effective_weight(size: u64) -> f64 {
    if size == 0 { 1.0 } else { size as f64 }
}

fn collapse_tiny(items: Vec<LayoutItem>, width: u16, height: u16) -> Vec<LayoutItem> {
    let area = width as f64 * height as f64;
    if area <= 0.0 {
        return items;
    }
    let min_fraction = (MIN_BLOCK_W as f64 * MIN_BLOCK_H as f64) / area;
    let total_weight: f64 = items.iter().map(|item| effective_weight(item.size)).sum();
    if total_weight <= 0.0 {
        return items;
    }

    let mut small_indices = Vec::new();
    for (index, item) in items.iter().enumerate() {
        if !item.deleted
            && matches!(item.key, LayoutKey::Node(_))
            && effective_weight(item.size) / total_weight < min_fraction
        {
            small_indices.push(index);
        }
    }

    if small_indices.len() < 2 || small_indices.len() == items.len() {
        return items;
    }

    let mut members = Vec::with_capacity(small_indices.len());
    let mut group_size = 0u64;
    for &index in &small_indices {
        if let LayoutKey::Node(id) = items[index].key {
            members.push(id);
            group_size = group_size.saturating_add(items[index].size);
        }
    }
    if members.len() != small_indices.len() {
        return items;
    }

    let mut small_flags = vec![false; items.len()];
    for &index in &small_indices {
        small_flags[index] = true;
    }

    let mut result = Vec::with_capacity(items.len() - small_indices.len() + 1);
    for (index, item) in items.into_iter().enumerate() {
        if !small_flags[index] {
            result.push(item);
        }
    }
    result.push(LayoutItem {
        key: LayoutKey::SmallGroup(members),
        size: group_size,
        deleted: false,
    });
    result
}

/// Compute a squarified treemap in cell coordinates.
///
/// Items are area-weighted by `size`; tiny items are collapsed into a single
/// `SmallGroup` block unless that would swallow the entire view. Deleted items
/// keep their weight and stay as individual blocks so they can render as gaps.
pub fn layout(items: &[LayoutItem], width: u16, height: u16) -> Vec<Placed> {
    if width == 0 || height == 0 || items.is_empty() {
        return Vec::new();
    }

    let mut items = collapse_tiny(items.to_vec(), width, height);
    items.sort_by(|a, b| {
        effective_weight(b.size)
            .partial_cmp(&effective_weight(a.size))
            .unwrap_or(Ordering::Equal)
    });

    let total_weight: f64 = items.iter().map(|item| effective_weight(item.size)).sum();
    if total_weight <= 0.0 {
        return Vec::new();
    }

    let physical = PhysRect {
        x: 0.0,
        y: 0.0,
        w: width as f64,
        h: height as f64 * CELL_ASPECT,
    };
    let total_area = physical.w * physical.h;

    let weighted: Vec<Weighted> = items
        .into_iter()
        .map(|item| Weighted {
            key: item.key,
            size: item.size,
            area: effective_weight(item.size) / total_weight * total_area,
        })
        .collect();

    let mut physical_rects = vec![None; weighted.len()];
    squarify(&weighted, physical, &mut physical_rects);

    let mut placed = Vec::new();
    for (item, maybe_rect) in weighted.into_iter().zip(physical_rects) {
        if let Some(phys_rect) = maybe_rect {
            let rect = to_cell_rect(phys_rect);
            if rect.w > 0 && rect.h > 0 {
                placed.push(Placed {
                    key: item.key,
                    size: item.size,
                    rect,
                });
            }
        }
    }
    placed
}

fn squarify(items: &[Weighted], initial: PhysRect, out: &mut [Option<PhysRect>]) {
    let mut remaining = initial;
    let mut row_start = 0usize;

    while row_start < items.len() {
        if remaining.w <= 0.0 || remaining.h <= 0.0 {
            break;
        }

        let mut row_end = row_start + 1;
        let mut row_area = items[row_start].area;
        while row_end < items.len() {
            let side = remaining.w.min(remaining.h);
            let current = worst(&items[row_start..row_end], side);
            let candidate = worst(&items[row_start..=row_end], side);
            if candidate <= current {
                row_area += items[row_end].area;
                row_end += 1;
            } else {
                break;
            }
        }

        let is_last_row = row_end == items.len();

        if remaining.w >= remaining.h {
            // Short side is height: lay the row as a vertical strip.
            let strip_w = if is_last_row {
                remaining.w
            } else {
                (row_area / remaining.h).clamp(0.0, remaining.w)
            };
            let bottom = remaining.y + remaining.h;
            let mut y = remaining.y;
            for index in row_start..row_end {
                let h = if index + 1 == row_end {
                    bottom - y
                } else if strip_w > 0.0 {
                    items[index].area / strip_w
                } else {
                    0.0
                };
                out[index] = Some(PhysRect {
                    x: remaining.x,
                    y,
                    w: strip_w,
                    h,
                });
                y += h;
            }
            remaining.x += strip_w;
            remaining.w = (remaining.w - strip_w).max(0.0);
        } else {
            // Short side is width: lay the row as a horizontal strip.
            let strip_h = if is_last_row {
                remaining.h
            } else {
                (row_area / remaining.w).clamp(0.0, remaining.h)
            };
            let right = remaining.x + remaining.w;
            let mut x = remaining.x;
            for index in row_start..row_end {
                let w = if index + 1 == row_end {
                    right - x
                } else if strip_h > 0.0 {
                    items[index].area / strip_h
                } else {
                    0.0
                };
                out[index] = Some(PhysRect {
                    x,
                    y: remaining.y,
                    w,
                    h: strip_h,
                });
                x += w;
            }
            remaining.y += strip_h;
            remaining.h = (remaining.h - strip_h).max(0.0);
        }

        row_start = row_end;
    }
}

fn worst(row: &[Weighted], side: f64) -> f64 {
    if side <= 0.0 || row.is_empty() {
        return f64::INFINITY;
    }
    let sum: f64 = row.iter().map(|item| item.area).sum();
    if sum <= 0.0 {
        return f64::INFINITY;
    }
    let max = row
        .iter()
        .map(|item| item.area)
        .fold(f64::NEG_INFINITY, f64::max);
    let min = row
        .iter()
        .map(|item| item.area)
        .fold(f64::INFINITY, f64::min);
    if min <= 0.0 {
        return f64::INFINITY;
    }
    let side_sq = side * side;
    let sum_sq = sum * sum;
    (side_sq * max / sum_sq).max(sum_sq / (side_sq * min))
}

fn to_cell_rect(rect: PhysRect) -> CellRect {
    let left = rect.x.round().max(0.0) as u32;
    let right = (rect.x + rect.w).round().max(0.0) as u32;
    let top = (rect.y / CELL_ASPECT).round().max(0.0) as u32;
    let bottom = ((rect.y + rect.h) / CELL_ASPECT).round().max(0.0) as u32;
    CellRect {
        x: left.min(u16::MAX as u32) as u16,
        y: top.min(u16::MAX as u32) as u16,
        w: right.saturating_sub(left).min(u16::MAX as u32) as u16,
        h: bottom.saturating_sub(top).min(u16::MAX as u32) as u16,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: usize, size: u64) -> LayoutItem {
        LayoutItem {
            key: LayoutKey::Node(id),
            size,
            deleted: false,
        }
    }

    fn deleted_item(id: usize, size: u64) -> LayoutItem {
        LayoutItem {
            key: LayoutKey::Node(id),
            size,
            deleted: true,
        }
    }

    fn assert_tiles(placed: &[Placed], width: u16, height: u16) {
        let mut cells = vec![0u8; width as usize * height as usize];
        let mut total_area = 0u64;
        for block in placed {
            let rect = block.rect;
            assert!(
                rect.x + rect.w <= width && rect.y + rect.h <= height,
                "block out of bounds: {rect:?} in {width}x{height}"
            );
            total_area += rect.w as u64 * rect.h as u64;
            for y in rect.y..rect.y + rect.h {
                for x in rect.x..rect.x + rect.w {
                    cells[y as usize * width as usize + x as usize] += 1;
                }
            }
        }
        assert_eq!(total_area, width as u64 * height as u64);
        assert!(
            cells.iter().all(|&count| count == 1),
            "expected every cell covered exactly once; zero: {}, overlapping: {}",
            cells.iter().filter(|&&c| c == 0).count(),
            cells.iter().filter(|&&c| c > 1).count()
        );
    }

    #[test]
    fn squarify_tiles_area_without_overlaps_or_gaps() {
        let cases: &[(&[u64], u16, u16)] = &[
            (&[500, 300, 100, 60, 30, 10, 5, 1], 80, 24),
            (&[1000, 1000, 1000, 1000], 40, 20),
            (&[7, 5, 3, 2, 1], 13, 7),
            (&[1; 20], 37, 15),
            (&[0, 0, 0], 10, 4),
        ];
        for (index, (sizes, width, height)) in cases.iter().enumerate() {
            let items: Vec<_> = sizes
                .iter()
                .enumerate()
                .map(|(id, &size)| item(id, size))
                .collect();
            let placed = layout(&items, *width, *height);
            assert_tiles(&placed, *width, *height);
            assert!(!placed.is_empty(), "case {index} produced no blocks");
        }
    }

    #[test]
    fn aspect_correction_gives_wider_cell_blocks_for_square_physical_blocks() {
        // 40 columns x 20 rows is a 40 x 40 physical square at CELL_ASPECT=2.
        let placed = layout(&[item(1, 100)], 40, 20);

        assert_eq!(placed.len(), 1);
        assert_eq!(
            placed[0].rect,
            CellRect {
                x: 0,
                y: 0,
                w: 40,
                h: 20
            }
        );
        assert!(placed[0].rect.w > placed[0].rect.h);
    }

    #[test]
    fn tiny_items_collapse_into_one_synthetic_group() {
        let mut items = vec![item(1, 1000)];
        for id in 2..=11 {
            items.push(item(id, 1));
        }

        let placed = layout(&items, 100, 30);

        assert_eq!(placed.len(), 2);
        let big = placed
            .iter()
            .find(|block| block.key == LayoutKey::Node(1))
            .unwrap();
        let group = placed
            .iter()
            .find(|block| matches!(block.key, LayoutKey::SmallGroup(_)))
            .unwrap();
        assert_eq!(big.size, 1000);
        assert_eq!(group.size, 10);
        assert_eq!(group.key, LayoutKey::SmallGroup((2..=11).collect()));
        assert_tiles(&placed, 100, 30);
    }

    #[test]
    fn lone_small_item_stays_a_normal_block() {
        let placed = layout(&[item(1, 1000), item(2, 1)], 80, 24);

        assert!(
            placed
                .iter()
                .all(|block| matches!(block.key, LayoutKey::Node(_)))
        );
        assert_tiles(&placed, 80, 24);
    }

    #[test]
    fn deleted_small_items_are_not_swallowed_by_group() {
        let mut items = vec![item(1, 1000), deleted_item(2, 1)];
        for id in 3..=22 {
            items.push(item(id, 1));
        }

        let placed = layout(&items, 100, 30);

        assert!(placed.iter().any(|block| block.key == LayoutKey::Node(2)));
        let group = placed
            .iter()
            .find(|block| matches!(block.key, LayoutKey::SmallGroup(_)))
            .unwrap();
        let expected: Vec<usize> = (3..=22).collect();
        assert_eq!(group.key, LayoutKey::SmallGroup(expected));
        assert_tiles(&placed, 100, 30);
    }

    #[test]
    fn collapse_applies_recursively_to_entered_groups() {
        // Same screen: sizes relative to the group total still leave tiny items.
        let items = vec![
            item(1, 96),
            item(2, 1),
            item(3, 1),
            item(4, 1),
            item(5, 1),
            item(6, 1),
        ];

        let placed = layout(&items, 20, 10);

        assert_eq!(placed.len(), 2);
        let group = placed
            .iter()
            .find(|block| matches!(block.key, LayoutKey::SmallGroup(_)))
            .unwrap();
        assert_eq!(group.key, LayoutKey::SmallGroup(vec![2, 3, 4, 5, 6]));
    }

    #[test]
    fn all_tiny_items_are_not_collapsed_into_one_block() {
        let items: Vec<_> = (0..30).map(|id| item(id, 1)).collect();

        let placed = layout(&items, 20, 10);

        assert_eq!(placed.len(), 30);
        assert!(
            placed
                .iter()
                .all(|block| matches!(block.key, LayoutKey::Node(_)))
        );
        assert_tiles(&placed, 20, 10);
    }

    #[test]
    fn zero_sized_items_tile_the_area() {
        let items = vec![item(1, 0), item(2, 0)];

        let placed = layout(&items, 20, 10);

        assert_eq!(placed.len(), 2);
        assert_tiles(&placed, 20, 10);
    }
}
