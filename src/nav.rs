use crate::layout::CellRect;

pub const PERPENDICULAR_WEIGHT: f64 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Down,
    Up,
    Right,
}

/// Find the best neighbor from `current` in `direction` using weighted
/// center-to-center distance. Ties resolve to the lower candidate id.
pub fn neighbor(
    current: CellRect,
    candidates: &[(usize, CellRect)],
    direction: Direction,
) -> Option<usize> {
    let (current_x, current_y) = current.center();
    let mut best: Option<(f64, usize)> = None;

    for &(id, rect) in candidates {
        let (x, y) = rect.center();
        let (primary, perpendicular) = match direction {
            Direction::Left if x < current_x => (current_x - x, (y - current_y).abs()),
            Direction::Right if x > current_x => (x - current_x, (y - current_y).abs()),
            Direction::Up if y < current_y => (current_y - y, (x - current_x).abs()),
            Direction::Down if y > current_y => (y - current_y, (x - current_x).abs()),
            _ => continue,
        };
        let score = primary + PERPENDICULAR_WEIGHT * perpendicular;
        match best {
            Some((best_score, best_id))
                if score > best_score || (score == best_score && id >= best_id) => {}
            _ => best = Some((score, id)),
        }
    }

    best.map(|(_, id)| id)
}

/// Pick the visually nearest remaining block (center distance) after a delete.
pub fn nearest(current: CellRect, candidates: &[(usize, CellRect)]) -> Option<usize> {
    let (current_x, current_y) = current.center();
    let mut best: Option<(f64, usize)> = None;

    for &(id, rect) in candidates {
        let (x, y) = rect.center();
        let dx = x - current_x;
        let dy = y - current_y;
        let score = dx * dx + dy * dy;
        match best {
            Some((best_score, best_id))
                if score > best_score || (score == best_score && id >= best_id) => {}
            _ => best = Some((score, id)),
        }
    }

    best.map(|(_, id)| id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: u16, y: u16, w: u16, h: u16) -> CellRect {
        CellRect { x, y, w, h }
    }

    #[test]
    fn moves_between_grid_neighbors() {
        let current = rect(0, 0, 10, 10);
        let candidates = vec![
            (0, current),
            (1, rect(10, 0, 10, 10)),
            (2, rect(0, 10, 10, 10)),
            (3, rect(10, 10, 10, 10)),
        ];

        assert_eq!(neighbor(current, &candidates, Direction::Right), Some(1));
        assert_eq!(neighbor(current, &candidates, Direction::Down), Some(2));
        assert_eq!(neighbor(current, &candidates, Direction::Left), None);
        assert_eq!(neighbor(current, &candidates, Direction::Up), None);
    }

    #[test]
    fn penalizes_perpendicular_offset() {
        let current = rect(50, 50, 10, 10);
        let candidates = vec![
            // Left and slightly closer in primary distance, but far off-axis.
            (1, rect(30, 70, 10, 10)),
            // Farther on-axis neighbour.
            (2, rect(20, 50, 10, 10)),
        ];

        assert_eq!(neighbor(current, &candidates, Direction::Left), Some(2));
    }

    #[test]
    fn requires_strict_direction_and_ignores_self() {
        let current = rect(0, 0, 10, 10);
        let candidates = vec![
            (0, current),
            (1, rect(0, 20, 10, 10)),
            (2, rect(20, 20, 10, 10)),
        ];

        assert_eq!(neighbor(current, &candidates, Direction::Left), None);
        assert_eq!(neighbor(current, &candidates, Direction::Right), Some(2));
        assert_eq!(neighbor(current, &candidates, Direction::Down), Some(1));
        assert_eq!(neighbor(current, &candidates, Direction::Up), None);
    }

    #[test]
    fn selects_expected_neighbors_on_irregular_layout() {
        let current = rect(30, 30, 10, 10);
        let candidates = vec![
            (1, rect(0, 0, 10, 20)),
            (2, rect(35, 0, 20, 10)),
            (3, rect(0, 35, 10, 20)),
            (4, rect(60, 35, 10, 10)),
        ];

        assert_eq!(neighbor(current, &candidates, Direction::Up), Some(2));
        assert_eq!(neighbor(current, &candidates, Direction::Left), Some(3));
        assert_eq!(neighbor(current, &candidates, Direction::Down), Some(4));
        assert_eq!(neighbor(current, &candidates, Direction::Right), Some(4));
    }

    #[test]
    fn nearest_picks_closest_center() {
        let current = rect(0, 0, 10, 10);
        let candidates = vec![
            (1, rect(100, 100, 10, 10)),
            (2, rect(20, 0, 10, 10)),
            (3, rect(0, 40, 10, 10)),
        ];

        assert_eq!(nearest(current, &candidates), Some(2));
        assert_eq!(nearest(current, &[]), None);
    }
}
