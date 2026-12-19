use std::path::PathBuf;

use crate::input::Action;
use crate::layout::{self, LayoutItem, LayoutKey, Placed};
use crate::nav::{self, Direction};
use crate::tree::{ROOT_INDEX, Tree};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewKind {
    Dir(usize),
    Group { owner: usize, members: Vec<usize> },
}

#[derive(Debug, Clone)]
pub struct ViewState {
    pub kind: ViewKind,
    pub placements: Vec<Placed>,
    pub selected: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Continue,
    Quit,
    QuitCd,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletePrompt {
    pub node_id: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteDetails {
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SelectionStatus {
    pub path: String,
    pub size: u64,
    pub percent: f64,
}

pub struct App {
    pub tree: Tree,
    pub root_path: PathBuf,
    pub views: Vec<ViewState>,
    pub prompt: Option<DeletePrompt>,
    pub notice: Option<String>,
    layout_width: u16,
    layout_height: u16,
}

impl App {
    pub fn new(tree: Tree, root_path: PathBuf, width: u16, height: u16) -> Self {
        let mut app = Self {
            tree,
            root_path,
            views: vec![ViewState {
                kind: ViewKind::Dir(ROOT_INDEX),
                placements: Vec::new(),
                selected: None,
            }],
            prompt: None,
            notice: None,
            layout_width: width,
            layout_height: height,
        };
        app.recompute_current();
        app
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        if self.layout_width == width && self.layout_height == height {
            return;
        }
        self.layout_width = width;
        self.layout_height = height;
        for index in 0..self.views.len() {
            self.recompute_at(index);
        }
    }

    pub fn current_view(&self) -> &ViewState {
        self.views.last().expect("app always has a view")
    }

    pub fn current_view_kind(&self) -> &ViewKind {
        &self.current_view().kind
    }

    pub fn current_dir_id(&self) -> usize {
        match self.current_view_kind() {
            ViewKind::Dir(id) => *id,
            ViewKind::Group { owner, .. } => *owner,
        }
    }

    pub fn current_path(&self) -> PathBuf {
        self.tree.node_path(&self.root_path, self.current_dir_id())
    }

    pub fn viewing_small_group(&self) -> bool {
        matches!(self.current_view_kind(), ViewKind::Group { .. })
    }

    pub fn current_total(&self) -> u64 {
        match self.current_view_kind() {
            ViewKind::Dir(id) => self.tree.nodes[*id].size,
            ViewKind::Group { members, .. } => members
                .iter()
                .filter(|&&id| !self.tree.nodes[id].deleted)
                .map(|&id| self.tree.nodes[id].size)
                .sum(),
        }
    }

    pub fn key_size(&self, key: &LayoutKey) -> u64 {
        match key {
            LayoutKey::Node(id) => self.tree.nodes[*id].size,
            LayoutKey::SmallGroup(members) => members
                .iter()
                .filter(|&&id| !self.tree.nodes[id].deleted)
                .map(|&id| self.tree.nodes[id].size)
                .sum(),
        }
    }

    pub fn key_is_active(&self, key: &LayoutKey) -> bool {
        match key {
            LayoutKey::Node(id) => !self.tree.nodes[*id].deleted,
            LayoutKey::SmallGroup(members) => {
                members.iter().any(|&id| !self.tree.nodes[id].deleted)
            }
        }
    }

    pub fn key_label(&self, key: &LayoutKey) -> String {
        match key {
            LayoutKey::Node(id) => self.tree.nodes[*id].name.to_string_lossy().into_owned(),
            LayoutKey::SmallGroup(members) => format!("… {} small items", members.len()),
        }
    }

    pub fn key_depth(&self, key: &LayoutKey) -> usize {
        match key {
            LayoutKey::Node(id) => self.tree.depth(*id),
            LayoutKey::SmallGroup(_) => self.tree.depth(self.current_dir_id()) + 1,
        }
    }

    pub fn selected_key(&self) -> Option<&LayoutKey> {
        let view = self.current_view();
        view.selected
            .and_then(|index| view.placements.get(index))
            .map(|placed| &placed.key)
    }

    pub fn selected_status(&self) -> Option<SelectionStatus> {
        let placed = self
            .current_view()
            .selected
            .and_then(|index| self.current_view().placements.get(index))?;
        let path = match &placed.key {
            LayoutKey::Node(id) => self
                .tree
                .node_path(&self.root_path, *id)
                .display()
                .to_string(),
            LayoutKey::SmallGroup(members) => self
                .tree
                .node_path(&self.root_path, self.current_dir_id())
                .join(format!("… {} small items", members.len()))
                .display()
                .to_string(),
        };
        let size = self.key_size(&placed.key);
        let total = self.current_total();
        let percent = if total == 0 {
            0.0
        } else {
            size as f64 / total as f64 * 100.0
        };
        Some(SelectionStatus {
            path,
            size,
            percent,
        })
    }

    pub fn prompt_details(&self) -> Option<DeleteDetails> {
        let prompt = self.prompt.as_ref()?;
        let node = self.tree.nodes.get(prompt.node_id)?;
        Some(DeleteDetails {
            path: self.tree.node_path(&self.root_path, prompt.node_id),
            is_dir: node.is_dir,
            size: node.size,
        })
    }

    pub fn handle_action(&mut self, action: Action) -> Outcome {
        if self.prompt.is_some() {
            return match action {
                Action::ConfirmDelete => {
                    self.confirm_delete();
                    Outcome::Continue
                }
                Action::CancelDelete => {
                    self.prompt = None;
                    Outcome::Continue
                }
                _ => {
                    self.prompt = None;
                    Outcome::Continue
                }
            };
        }

        self.notice = None;

        match action {
            Action::MoveLeft => self.move_selection(Direction::Left),
            Action::MoveDown => self.move_selection(Direction::Down),
            Action::MoveUp => self.move_selection(Direction::Up),
            Action::MoveRight => self.move_selection(Direction::Right),
            Action::Drill => self.drill(),
            Action::Up => self.go_up(),
            Action::SelectLargest => self.select_extreme(true),
            Action::SelectSmallest => self.select_extreme(false),
            Action::Delete => self.open_delete_prompt(),
            Action::ConfirmDelete | Action::CancelDelete => {}
            Action::Refresh => self.recompute_current(),
            Action::QuitCd => return Outcome::QuitCd,
            Action::Quit => return Outcome::Quit,
        }
        Outcome::Continue
    }

    fn items_for_kind(&self, kind: &ViewKind) -> Vec<LayoutItem> {
        let ids: Vec<usize> = match kind {
            ViewKind::Dir(id) => self.tree.nodes[*id].children.clone(),
            ViewKind::Group { members, .. } => members.clone(),
        };
        ids.into_iter()
            .map(|id| LayoutItem {
                key: LayoutKey::Node(id),
                size: self.tree.nodes[id].size,
                deleted: self.tree.nodes[id].deleted,
            })
            .collect()
    }

    fn recompute_current(&mut self) {
        let index = self.views.len() - 1;
        self.recompute_at(index);
    }

    fn recompute_at(&mut self, index: usize) {
        let old_key = {
            let view = &self.views[index];
            view.selected
                .and_then(|selected| view.placements.get(selected))
                .map(|placed| placed.key.clone())
        };
        let kind = self.views[index].kind.clone();
        let items = self.items_for_kind(&kind);
        let placements = layout::layout(&items, self.layout_width, self.layout_height);
        let selected = old_key
            .and_then(|key| placements.iter().position(|placed| placed.key == key))
            .or_else(|| {
                placements
                    .iter()
                    .position(|placed| self.key_is_active(&placed.key))
            });
        self.views[index].placements = placements;
        self.views[index].selected = selected;
    }

    fn active_candidates_excluding(
        &self,
        excluded: Option<usize>,
    ) -> Vec<(usize, layout::CellRect)> {
        self.current_view()
            .placements
            .iter()
            .enumerate()
            .filter(|(index, placed)| Some(*index) != excluded && self.key_is_active(&placed.key))
            .map(|(index, placed)| (index, placed.rect))
            .collect()
    }

    fn move_selection(&mut self, direction: Direction) {
        let Some(selected) = self.current_view().selected else {
            return;
        };
        let Some(current_rect) = self.current_view().placements.get(selected).map(|p| p.rect)
        else {
            return;
        };
        let candidates = self.active_candidates_excluding(Some(selected));
        if let Some(next) = nav::neighbor(current_rect, &candidates, direction) {
            self.views.last_mut().unwrap().selected = Some(next);
        }
    }

    fn drill(&mut self) {
        let Some(key) = self.selected_key().cloned() else {
            return;
        };
        if !self.key_is_active(&key) {
            return;
        }
        match key {
            LayoutKey::Node(id) if self.tree.nodes[id].is_dir => {
                self.push_view(ViewKind::Dir(id));
            }
            LayoutKey::Node(_) => {}
            LayoutKey::SmallGroup(members) => {
                let owner = self.current_dir_id();
                self.push_view(ViewKind::Group { owner, members });
            }
        }
    }

    fn push_view(&mut self, kind: ViewKind) {
        self.views.push(ViewState {
            kind,
            placements: Vec::new(),
            selected: None,
        });
        self.recompute_current();
    }

    fn go_up(&mut self) {
        if self.views.len() <= 1 {
            return;
        }
        self.views.pop();
        self.recompute_current();
    }

    fn select_extreme(&mut self, largest: bool) {
        let placements = self.current_view().placements.clone();
        let mut best: Option<(usize, u64)> = None;
        for (index, placed) in placements.iter().enumerate() {
            if !self.key_is_active(&placed.key) {
                continue;
            }
            let size = self.key_size(&placed.key);
            let replace = match best {
                None => true,
                Some((_, best_size)) => {
                    if largest {
                        size > best_size
                    } else {
                        size < best_size
                    }
                }
            };
            if replace {
                best = Some((index, size));
            }
        }
        if let Some((index, _)) = best {
            self.views.last_mut().unwrap().selected = Some(index);
        }
    }

    fn open_delete_prompt(&mut self) {
        let Some(key) = self.selected_key().cloned() else {
            return;
        };
        match key {
            LayoutKey::Node(id) if id == ROOT_INDEX => {
                self.notice = Some("Refusing to delete the scan root".to_string());
            }
            LayoutKey::Node(id) if self.tree.nodes[id].deleted => {}
            LayoutKey::Node(id) => self.prompt = Some(DeletePrompt { node_id: id }),
            LayoutKey::SmallGroup(_) => {
                self.notice =
                    Some("Enter the small-items group and select an item to delete".to_string());
            }
        }
    }

    fn confirm_delete(&mut self) {
        let Some(prompt) = self.prompt.take() else {
            return;
        };
        let deleted_rect = self
            .current_view()
            .selected
            .and_then(|index| self.current_view().placements.get(index))
            .map(|placed| placed.rect);

        match self.tree.delete_node(&self.root_path, prompt.node_id) {
            Ok(()) => {
                let candidates = self.active_candidates_excluding(None);
                let next = deleted_rect
                    .and_then(|rect| nav::nearest(rect, &candidates))
                    .or_else(|| candidates.first().map(|&(index, _)| index));
                self.views.last_mut().unwrap().selected = next;
            }
            Err(error) => {
                self.notice = Some(format!("Delete failed: {error:#}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan;
    use std::ffi::OsString;
    use std::fs;
    use tempfile::tempdir;

    fn synthetic_tree() -> Tree {
        let mut tree = Tree::new();
        tree.add_root(OsString::from("root"));
        tree
    }

    fn select_key(app: &mut App, key: LayoutKey) {
        let index = app
            .current_view()
            .placements
            .iter()
            .position(|placed| placed.key == key)
            .expect("key should be visible");
        app.views.last_mut().unwrap().selected = Some(index);
    }

    #[test]
    fn starts_with_largest_active_child_selected() {
        let temp = tempdir().unwrap();
        fs::write(temp.path().join("small"), vec![b's'; 200]).unwrap();
        fs::write(temp.path().join("large"), vec![b'l'; 80_000]).unwrap();
        let tree = scan::scan(temp.path()).unwrap();
        let large_id = tree.nodes[0]
            .children
            .iter()
            .copied()
            .find(|&id| tree.nodes[id].name == "large")
            .unwrap();

        let app = App::new(tree, temp.path().to_path_buf(), 80, 24);

        assert_eq!(app.selected_key(), Some(&LayoutKey::Node(large_id)));
        let status = app.selected_status().unwrap();
        assert!(status.path.ends_with("/large"));
        assert!(status.percent > 50.0);
    }

    #[test]
    fn drill_and_up_restore_parent_selection() {
        let mut tree = synthetic_tree();
        let sub = tree.add_child(0, OsString::from("sub"), 100, true);
        tree.add_child(sub, OsString::from("inside"), 100, false);
        tree.add_child(0, OsString::from("other"), 50, false);
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"), 80, 24);

        select_key(&mut app, LayoutKey::Node(sub));
        let outcome = app.handle_action(Action::Drill);
        assert_eq!(outcome, Outcome::Continue);
        assert_eq!(app.current_view_kind(), &ViewKind::Dir(sub));
        assert_eq!(app.selected_key(), Some(&LayoutKey::Node(sub + 1)));

        app.handle_action(Action::Up);
        assert_eq!(app.current_view_kind(), &ViewKind::Dir(0));
        assert_eq!(app.selected_key(), Some(&LayoutKey::Node(sub)));
    }

    #[test]
    fn spatial_actions_move_selection_to_neighbor() {
        let mut tree = synthetic_tree();
        tree.add_child(0, OsString::from("a"), 1000, false);
        tree.add_child(0, OsString::from("b"), 500, false);
        tree.add_child(0, OsString::from("c"), 400, false);
        tree.add_child(0, OsString::from("d"), 300, false);
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"), 80, 24);

        let before = app.current_view().selected.unwrap();
        let current_rect = app.current_view().placements[before].rect;
        let candidates: Vec<_> = app
            .current_view()
            .placements
            .iter()
            .enumerate()
            .filter(|(index, placed)| *index != before && app.key_is_active(&placed.key))
            .map(|(index, placed)| (index, placed.rect))
            .collect();
        let expected = nav::neighbor(current_rect, &candidates, Direction::Right);

        app.handle_action(Action::MoveRight);

        assert_eq!(app.current_view().selected, expected);
    }

    #[test]
    fn tiny_group_is_enterable_and_back_restores_group_selection() {
        let mut tree = synthetic_tree();
        let big = tree.add_child(0, OsString::from("big"), 10_000, false);
        for index in 0..10 {
            tree.add_child(0, OsString::from(format!("tiny-{index}")), 10, false);
        }
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"), 100, 20);
        let group_key = app
            .current_view()
            .placements
            .iter()
            .map(|placed| placed.key.clone())
            .find(|key| matches!(key, LayoutKey::SmallGroup(_)))
            .expect("tiny items should collapse");
        let LayoutKey::SmallGroup(members) = group_key.clone() else {
            unreachable!()
        };
        assert_eq!(members.len(), 10);
        select_key(&mut app, group_key.clone());
        assert_eq!(
            app.selected_status().unwrap().path,
            "/tmp/diskx-test/… 10 small items"
        );

        app.handle_action(Action::Drill);

        assert!(app.viewing_small_group());
        assert_eq!(app.current_view().placements.len(), 10);
        assert!(matches!(app.selected_key(), Some(LayoutKey::Node(_))));
        assert!(
            app.selected_status()
                .unwrap()
                .path
                .starts_with("/tmp/diskx-test/")
        );

        app.handle_action(Action::Up);

        assert!(!app.viewing_small_group());
        assert_eq!(app.selected_key(), Some(&group_key));
        assert!(
            app.current_view()
                .placements
                .iter()
                .any(|placed| placed.key == LayoutKey::Node(big))
        );
    }

    #[test]
    fn delete_prompt_cancel_keeps_file_and_confirm_freezes_layout() {
        let temp = tempdir().unwrap();
        let big = temp.path().join("big.bin");
        let small = temp.path().join("small.bin");
        fs::write(&big, vec![b'b'; 64 * 1024]).unwrap();
        fs::write(&small, vec![b's'; 4 * 1024]).unwrap();
        let tree = scan::scan(temp.path()).unwrap();
        let big_id = tree.nodes[0]
            .children
            .iter()
            .copied()
            .find(|&id| tree.nodes[id].name == "big.bin")
            .unwrap();
        let mut app = App::new(tree, temp.path().to_path_buf(), 80, 24);
        select_key(&mut app, LayoutKey::Node(big_id));
        let frozen_placements = app.current_view().placements.clone();
        let root_before = app.tree.nodes[0].size;
        let big_size = app.tree.nodes[big_id].size;

        app.handle_action(Action::Delete);
        assert!(app.prompt.is_some());
        app.handle_action(Action::CancelDelete);
        assert!(app.prompt.is_none());
        assert!(big.exists());

        app.handle_action(Action::Delete);
        let details = app.prompt_details().unwrap();
        assert_eq!(details.path, big);
        assert!(!details.is_dir);
        assert_eq!(details.size, big_size);
        app.handle_action(Action::ConfirmDelete);

        assert!(!big.exists());
        assert!(app.prompt.is_none());
        assert!(app.tree.nodes[big_id].deleted);
        assert_eq!(app.tree.nodes[0].size, root_before - big_size);
        assert_eq!(app.current_total(), root_before - big_size);
        assert_eq!(app.current_view().placements, frozen_placements);
        let selected = app.selected_key().unwrap();
        assert!(matches!(selected, LayoutKey::Node(id) if *id != big_id));
        assert!(
            app.current_view().placements[app.current_view().selected.unwrap()]
                .key
                .eq(selected)
        );
    }

    #[test]
    fn delete_failure_leaves_tree_and_shows_notice() {
        let temp = tempdir().unwrap();
        let file = temp.path().join("file.bin");
        fs::write(&file, vec![b'x'; 32 * 1024]).unwrap();
        let tree = scan::scan(temp.path()).unwrap();
        let id = tree.nodes[0].children[0];
        let mut app = App::new(tree, temp.path().to_path_buf(), 80, 24);
        let root_before = app.tree.nodes[0].size;
        fs::remove_file(&file).unwrap();

        app.handle_action(Action::Delete);
        app.handle_action(Action::ConfirmDelete);

        assert!(!app.tree.nodes[id].deleted);
        assert_eq!(app.tree.nodes[0].size, root_before);
        assert!(
            app.notice
                .as_deref()
                .unwrap_or("")
                .contains("Delete failed")
        );
        assert!(app.prompt.is_none());
    }

    #[test]
    fn delete_directory_removes_tree_and_group_cannot_be_deleted_directly() {
        let temp = tempdir().unwrap();
        let dir = temp.path().join("target");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("inside.bin"), vec![b'x'; 16 * 1024]).unwrap();
        let tree = scan::scan(temp.path()).unwrap();
        let dir_id = tree.nodes[0].children[0];
        let mut app = App::new(tree, temp.path().to_path_buf(), 80, 24);
        select_key(&mut app, LayoutKey::Node(dir_id));

        app.handle_action(Action::Delete);
        assert!(app.prompt_details().unwrap().is_dir);
        app.handle_action(Action::ConfirmDelete);

        assert!(!dir.exists());
        assert!(app.tree.nodes[dir_id].deleted);
        assert_eq!(app.tree.nodes[0].size, 0);

        let mut tree = synthetic_tree();
        tree.add_child(0, OsString::from("big"), 10_000, false);
        for index in 0..10 {
            tree.add_child(0, OsString::from(format!("tiny-{index}")), 10, false);
        }
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"), 100, 20);
        let group_key = app
            .current_view()
            .placements
            .iter()
            .map(|placed| placed.key.clone())
            .find(|key| matches!(key, LayoutKey::SmallGroup(_)))
            .unwrap();
        select_key(&mut app, group_key);
        app.handle_action(Action::Delete);
        assert!(app.prompt.is_none());
        assert!(app.notice.as_deref().unwrap_or("").contains("small-items"));
    }

    #[test]
    fn quit_actions_return_outcomes_and_current_path_tracks_drilled_dir() {
        let mut tree = synthetic_tree();
        let sub = tree.add_child(0, OsString::from("sub"), 100, true);
        tree.add_child(sub, OsString::from("file"), 100, false);
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"), 80, 24);
        select_key(&mut app, LayoutKey::Node(sub));
        app.handle_action(Action::Drill);

        assert_eq!(app.current_path(), PathBuf::from("/tmp/diskx-test/sub"));
        assert_eq!(app.handle_action(Action::QuitCd), Outcome::QuitCd);
        assert_eq!(app.handle_action(Action::Quit), Outcome::Quit);
    }

    #[test]
    fn refresh_recomputes_layout_and_selects_extremes() {
        let mut tree = synthetic_tree();
        let big = tree.add_child(0, OsString::from("big"), 5000, false);
        let tiny = tree.add_child(0, OsString::from("tiny"), 50, false);
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"), 80, 24);

        app.handle_action(Action::SelectSmallest);
        assert_eq!(app.selected_key(), Some(&LayoutKey::Node(tiny)));
        app.handle_action(Action::SelectLargest);
        assert_eq!(app.selected_key(), Some(&LayoutKey::Node(big)));

        let layout_before = app.current_view().placements.clone();
        app.resize(100, 30);
        assert_ne!(app.current_view().placements, layout_before);
        app.handle_action(Action::Refresh);
        assert_eq!(app.selected_key(), Some(&LayoutKey::Node(big)));
    }
}
