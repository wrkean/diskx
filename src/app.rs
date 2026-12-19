use std::collections::HashSet;
use std::path::PathBuf;

use crate::input::Action;
use crate::tree::{ROOT_INDEX, Tree};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub node_id: usize,
    pub depth: usize,
    pub expanded: bool,
    pub is_dir: bool,
    pub is_last: bool,
}

pub struct App {
    pub tree: Tree,
    pub root_path: PathBuf,
    pub current_dir: usize,
    pub expanded: HashSet<usize>,
    pub selected: Option<usize>,
    pub prompt: Option<DeletePrompt>,
    pub notice: Option<String>,
}

impl App {
    pub fn new(tree: Tree, root_path: PathBuf) -> Self {
        let mut app = Self {
            tree,
            root_path,
            current_dir: ROOT_INDEX,
            expanded: HashSet::new(),
            selected: None,
            prompt: None,
            notice: None,
        };
        app.normalize_selection();
        app
    }

    pub fn current_path(&self) -> PathBuf {
        self.tree.node_path(&self.root_path, self.current_dir)
    }

    pub fn current_total(&self) -> u64 {
        self.tree.nodes[self.current_dir].size
    }

    fn active_children(&self, parent: usize) -> Vec<usize> {
        let mut children: Vec<usize> = self.tree.nodes[parent]
            .children
            .iter()
            .copied()
            .filter(|&id| !self.tree.nodes[id].deleted)
            .collect();
        children.sort_by(|&a, &b| {
            self.tree.nodes[b]
                .size
                .cmp(&self.tree.nodes[a].size)
                .then_with(|| a.cmp(&b))
        });
        children
    }

    /// Flattened rows for the current directory, recursively expanding any
    /// expanded directories to arbitrary depth.
    pub fn visible_rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        self.push_visible_rows(self.current_dir, 0, &mut rows);
        rows
    }

    fn push_visible_rows(&self, parent: usize, depth: usize, rows: &mut Vec<Row>) {
        let children = self.active_children(parent);
        let count = children.len();
        for (index, id) in children.into_iter().enumerate() {
            let is_dir = self.tree.nodes[id].is_dir;
            let expanded = is_dir && self.expanded.contains(&id);
            rows.push(Row {
                node_id: id,
                depth,
                expanded,
                is_dir,
                is_last: index + 1 == count,
            });
            if expanded {
                self.push_visible_rows(id, depth + 1, rows);
            }
        }
    }

    pub fn selected_node(&self) -> Option<usize> {
        let id = self.selected?;
        self.tree
            .nodes
            .get(id)
            .filter(|node| !node.deleted)
            .map(|_| id)
    }

    pub fn selected_status(&self) -> Option<SelectionStatus> {
        let id = self.selected_node()?;
        let rows = self.visible_rows();
        if !rows.iter().any(|row| row.node_id == id) {
            return None;
        }
        let size = self.tree.nodes[id].size;
        let total = self.current_total();
        let percent = if total == 0 {
            0.0
        } else {
            size as f64 / total as f64 * 100.0
        };
        Some(SelectionStatus {
            path: self
                .tree
                .node_path(&self.root_path, id)
                .display()
                .to_string(),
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
            Action::SelectNext => self.select_relative(true),
            Action::SelectPrevious => self.select_relative(false),
            Action::Expand => self.toggle_expand(),
            Action::Enter => self.enter_selected(),
            Action::Up => self.go_up(),
            Action::SelectFirst => self.select_first(),
            Action::SelectLast => self.select_last(),
            Action::Delete => self.open_delete_prompt(),
            Action::ConfirmDelete | Action::CancelDelete => {}
            Action::QuitCd => return Outcome::QuitCd,
            Action::Quit => return Outcome::Quit,
        }
        Outcome::Continue
    }

    fn normalize_selection(&mut self) {
        let rows = self.visible_rows();
        if rows.is_empty() {
            self.selected = None;
            return;
        }
        if self
            .selected
            .is_none_or(|id| !rows.iter().any(|row| row.node_id == id))
        {
            self.selected = Some(rows[0].node_id);
        }
    }

    fn select_relative(&mut self, forward: bool) {
        let rows = self.visible_rows();
        if rows.is_empty() {
            self.selected = None;
            return;
        }
        let current = self
            .selected
            .and_then(|id| rows.iter().position(|row| row.node_id == id))
            .unwrap_or(0);
        let next = if forward {
            (current + 1).min(rows.len() - 1)
        } else {
            current.saturating_sub(1)
        };
        self.selected = Some(rows[next].node_id);
    }

    fn select_first(&mut self) {
        self.selected = self.visible_rows().first().map(|row| row.node_id);
    }

    fn select_last(&mut self) {
        self.selected = self.visible_rows().last().map(|row| row.node_id);
    }

    fn toggle_expand(&mut self) {
        let Some(id) = self.selected else {
            return;
        };
        let Some(row) = self
            .visible_rows()
            .into_iter()
            .find(|row| row.node_id == id)
        else {
            return;
        };
        if !row.is_dir {
            return;
        }

        if self.expanded.remove(&id) {
            let rows = self.visible_rows();
            if self
                .selected
                .is_none_or(|selected| !rows.iter().any(|row| row.node_id == selected))
            {
                self.selected = Some(id);
            }
            self.normalize_selection();
        } else {
            self.expanded.insert(id);
        }
    }

    fn enter_selected(&mut self) {
        let Some(id) = self.selected_node() else {
            return;
        };
        if !self.tree.nodes[id].is_dir {
            return;
        }
        self.current_dir = id;
        self.expanded.clear();
        self.selected = None;
        self.normalize_selection();
    }

    fn go_up(&mut self) {
        let Some(parent) = self.tree.nodes[self.current_dir].parent else {
            return;
        };
        let left = self.current_dir;
        self.current_dir = parent;
        self.expanded.clear();
        self.selected = Some(left);
        self.normalize_selection();
    }

    fn open_delete_prompt(&mut self) {
        let Some(id) = self.selected_node() else {
            return;
        };
        if id == ROOT_INDEX {
            self.notice = Some("Refusing to delete the scan root".to_string());
            return;
        }
        self.prompt = Some(DeletePrompt { node_id: id });
    }

    fn confirm_delete(&mut self) {
        let Some(prompt) = self.prompt.take() else {
            return;
        };
        let old_index = self
            .visible_rows()
            .iter()
            .position(|row| row.node_id == prompt.node_id)
            .unwrap_or(0);

        match self.tree.delete_node(&self.root_path, prompt.node_id) {
            Ok(()) => {
                self.expanded.remove(&prompt.node_id);
                let rows = self.visible_rows();
                self.selected = if rows.is_empty() {
                    None
                } else {
                    Some(rows[old_index.min(rows.len() - 1)].node_id)
                };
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

    fn row_ids(app: &App) -> Vec<usize> {
        app.visible_rows().iter().map(|row| row.node_id).collect()
    }

    fn select_node(app: &mut App, id: usize) {
        app.selected = Some(id);
    }

    #[test]
    fn starts_with_sorted_rows_and_largest_selected() {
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
        let small_id = tree.nodes[0]
            .children
            .iter()
            .copied()
            .find(|&id| tree.nodes[id].name == "small")
            .unwrap();

        let app = App::new(tree, temp.path().to_path_buf());

        assert_eq!(row_ids(&app), vec![large_id, small_id]);
        assert_eq!(app.selected, Some(large_id));
        let status = app.selected_status().unwrap();
        assert!(status.path.ends_with("/large"));
        assert!(status.percent > 50.0);
    }

    #[test]
    fn enter_and_up_restore_parent_selection() {
        let mut tree = synthetic_tree();
        let sub = tree.add_child(0, OsString::from("sub"), 100, true);
        let inside = tree.add_child(sub, OsString::from("inside"), 100, false);
        let other = tree.add_child(0, OsString::from("other"), 50, false);
        tree.nodes[0].size = 150;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"));

        select_node(&mut app, sub);
        let outcome = app.handle_action(Action::Enter);
        assert_eq!(outcome, Outcome::Continue);
        assert_eq!(app.current_dir, sub);
        assert_eq!(app.selected, Some(inside));
        assert_eq!(row_ids(&app), vec![inside]);

        app.handle_action(Action::Up);
        assert_eq!(app.current_dir, ROOT_INDEX);
        assert_eq!(app.selected, Some(sub));
        assert_eq!(row_ids(&app), vec![sub, other]);
    }

    #[test]
    fn enter_on_file_and_up_at_root_are_noops() {
        let mut tree = synthetic_tree();
        let file = tree.add_child(0, OsString::from("file"), 100, false);
        tree.nodes[0].size = 100;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"));
        select_node(&mut app, file);

        app.handle_action(Action::Enter);
        app.handle_action(Action::Up);

        assert_eq!(app.current_dir, ROOT_INDEX);
        assert_eq!(app.selected, Some(file));
    }

    #[test]
    fn expand_recursively_shows_children_to_arbitrary_depth_and_collapse_hides_them() {
        let mut tree = synthetic_tree();
        let sub = tree.add_child(0, OsString::from("sub"), 100, true);
        let child_small = tree.add_child(sub, OsString::from("small"), 30, false);
        let child_big = tree.add_child(sub, OsString::from("big"), 70, true);
        let grand = tree.add_child(child_big, OsString::from("grand"), 70, true);
        let great = tree.add_child(grand, OsString::from("great"), 70, false);
        let sibling = tree.add_child(0, OsString::from("other"), 50, false);
        tree.nodes[0].size = 150;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"));
        select_node(&mut app, sub);

        app.handle_action(Action::Expand);
        assert_eq!(
            row_ids(&app),
            vec![sub, child_big, child_small, sibling],
            "children sorted by size"
        );
        assert!(app.visible_rows()[0].expanded);
        assert_eq!(app.visible_rows()[1].depth, 1);
        assert!(app.visible_rows()[1].is_dir);
        assert!(!app.visible_rows()[1].expanded);

        select_node(&mut app, child_big);
        app.handle_action(Action::Expand);
        assert_eq!(
            row_ids(&app),
            vec![sub, child_big, grand, child_small, sibling]
        );
        assert_eq!(app.visible_rows()[2].depth, 2);
        assert!(app.visible_rows()[1].expanded);

        select_node(&mut app, grand);
        app.handle_action(Action::Expand);
        assert_eq!(
            row_ids(&app),
            vec![sub, child_big, grand, great, child_small, sibling],
            "expands to depth 3"
        );
        assert_eq!(app.visible_rows()[3].depth, 3);
        assert!(app.visible_rows()[2].expanded);

        select_node(&mut app, child_big);
        app.handle_action(Action::Expand);
        assert_eq!(
            row_ids(&app),
            vec![sub, child_big, child_small, sibling],
            "collapsing a nested directory hides its subtree"
        );

        select_node(&mut app, sub);
        app.handle_action(Action::Expand);
        assert_eq!(row_ids(&app), vec![sub, sibling]);
        assert!(!app.visible_rows()[0].expanded);
    }

    #[test]
    fn enter_from_expanded_child_goes_to_its_real_parent_on_up() {
        let mut tree = synthetic_tree();
        let sub = tree.add_child(0, OsString::from("sub"), 100, true);
        let inner = tree.add_child(sub, OsString::from("inner"), 100, true);
        let leaf = tree.add_child(inner, OsString::from("leaf"), 100, false);
        tree.nodes[0].size = 100;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"));

        select_node(&mut app, sub);
        app.handle_action(Action::Expand);
        select_node(&mut app, inner);
        app.handle_action(Action::Enter);
        assert_eq!(app.current_dir, inner);
        assert_eq!(row_ids(&app), vec![leaf]);

        app.handle_action(Action::Up);
        assert_eq!(app.current_dir, sub);
        assert_eq!(row_ids(&app), vec![inner]);
        assert_eq!(app.selected, Some(inner));
    }

    #[test]
    fn next_previous_first_last_stay_on_visible_rows() {
        let mut tree = synthetic_tree();
        let a = tree.add_child(0, OsString::from("a"), 400, false);
        let b = tree.add_child(0, OsString::from("b"), 300, false);
        let c = tree.add_child(0, OsString::from("c"), 200, false);
        tree.nodes[0].size = 900;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"));

        assert_eq!(app.selected, Some(a));
        app.handle_action(Action::SelectPrevious);
        assert_eq!(app.selected, Some(a));
        app.handle_action(Action::SelectNext);
        assert_eq!(app.selected, Some(b));
        app.handle_action(Action::SelectNext);
        assert_eq!(app.selected, Some(c));
        app.handle_action(Action::SelectNext);
        assert_eq!(app.selected, Some(c));
        app.handle_action(Action::SelectPrevious);
        assert_eq!(app.selected, Some(b));
        app.handle_action(Action::SelectFirst);
        assert_eq!(app.selected, Some(a));
        app.handle_action(Action::SelectLast);
        assert_eq!(app.selected, Some(c));
    }

    #[test]
    fn delete_prompt_cancel_keeps_file_and_confirm_removes_row() {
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
        let small_id = tree.nodes[0]
            .children
            .iter()
            .copied()
            .find(|&id| tree.nodes[id].name == "small.bin")
            .unwrap();
        let mut app = App::new(tree, temp.path().to_path_buf());
        let root_before = app.tree.nodes[0].size;
        let big_size = app.tree.nodes[big_id].size;
        assert_eq!(app.selected, Some(big_id));

        app.handle_action(Action::Delete);
        assert_eq!(app.prompt_details().unwrap().path, big);
        assert!(!app.prompt_details().unwrap().is_dir);
        app.handle_action(Action::CancelDelete);
        assert!(app.prompt.is_none());
        assert!(big.exists());

        app.handle_action(Action::Delete);
        app.handle_action(Action::ConfirmDelete);

        assert!(!big.exists());
        assert!(app.prompt.is_none());
        assert_eq!(row_ids(&app), vec![small_id]);
        assert_eq!(app.selected, Some(small_id));
        assert_eq!(app.tree.nodes[0].size, root_before - big_size);
        assert_eq!(app.current_total(), root_before - big_size);
    }

    #[test]
    fn delete_failure_leaves_row_and_shows_notice() {
        let temp = tempdir().unwrap();
        let file = temp.path().join("file.bin");
        fs::write(&file, vec![b'x'; 32 * 1024]).unwrap();
        let tree = scan::scan(temp.path()).unwrap();
        let id = tree.nodes[0].children[0];
        let mut app = App::new(tree, temp.path().to_path_buf());
        let root_before = app.tree.nodes[0].size;
        fs::remove_file(&file).unwrap();

        app.handle_action(Action::Delete);
        app.handle_action(Action::ConfirmDelete);

        assert!(!app.tree.nodes[id].deleted);
        assert_eq!(row_ids(&app), vec![id]);
        assert_eq!(app.selected, Some(id));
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
    fn delete_expanded_directory_removes_children_and_updates_totals() {
        let temp = tempdir().unwrap();
        let dir = temp.path().join("target");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("inside.bin"), vec![b'x'; 16 * 1024]).unwrap();
        let tree = scan::scan(temp.path()).unwrap();
        let dir_id = tree.nodes[0]
            .children
            .iter()
            .copied()
            .find(|&id| tree.nodes[id].name == "target")
            .unwrap();
        let mut app = App::new(tree, temp.path().to_path_buf());
        assert_eq!(app.selected, Some(dir_id));

        app.handle_action(Action::Expand);
        assert_eq!(app.visible_rows().len(), 2);
        app.handle_action(Action::Delete);
        assert!(app.prompt_details().unwrap().is_dir);
        app.handle_action(Action::ConfirmDelete);

        assert!(!dir.exists());
        assert!(app.visible_rows().is_empty());
        assert_eq!(app.selected, None);
        assert_eq!(app.tree.nodes[0].size, 0);
    }

    #[test]
    fn quit_actions_and_current_path_follow_entered_directory() {
        let mut tree = synthetic_tree();
        let sub = tree.add_child(0, OsString::from("sub"), 100, true);
        tree.add_child(sub, OsString::from("file"), 100, false);
        tree.nodes[0].size = 100;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"));
        select_node(&mut app, sub);
        app.handle_action(Action::Enter);

        assert_eq!(app.current_path(), PathBuf::from("/tmp/diskx-test/sub"));
        assert_eq!(app.handle_action(Action::QuitCd), Outcome::QuitCd);
        assert_eq!(app.handle_action(Action::Quit), Outcome::Quit);
    }
}
