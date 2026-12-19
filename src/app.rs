use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::input::{Action, Keymap};
use crate::tree::{ROOT_INDEX, Tree};
use crate::zoxide;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Continue,
    Quit,
    QuitCd,
    /// Zoxide target or filesystem parent lies outside the scanned tree;
    /// scan it and replace the view, optionally re-selecting `select`.
    Rescan {
        path: PathBuf,
        select: Option<PathBuf>,
    },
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoxideEntry {
    pub node_id: Option<usize>,
    pub path: PathBuf,
    /// Path shown to the user, relative to the scan root when inside it.
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZoxidePicker {
    pub query: String,
    pub entries: Vec<ZoxideEntry>,
    pub selected: usize,
}

impl ZoxidePicker {
    pub fn matches(&self) -> Vec<&ZoxideEntry> {
        self.entries
            .iter()
            .filter(|entry| path_matches(&entry.path.to_string_lossy(), &self.query))
            .collect()
    }

    pub fn selected_entry(&self) -> Option<&ZoxideEntry> {
        self.matches().get(self.selected).copied()
    }

    fn clamp_selection(&mut self) {
        let len = self.matches().len();
        if len == 0 {
            self.selected = 0;
        } else if self.selected >= len {
            self.selected = len - 1;
        }
    }
}

fn path_matches(path: &str, query: &str) -> bool {
    let components: Vec<Vec<char>> = path
        .to_lowercase()
        .split('/')
        .filter(|component| !component.is_empty())
        .map(|component| component.chars().collect())
        .collect();
    let mut next_component = 0;
    for token in query.split_whitespace() {
        let token: Vec<char> = token.to_lowercase().chars().collect();
        let mut matched = false;
        while next_component < components.len() {
            let component = &components[next_component];
            next_component += 1;
            if is_subsequence(&token, component) {
                matched = true;
                break;
            }
        }
        if !matched {
            return false;
        }
    }
    true
}

fn is_subsequence(needle: &[char], haystack: &[char]) -> bool {
    let mut haystack = haystack.iter();
    needle
        .iter()
        .all(|wanted| haystack.any(|character| character == wanted))
}

pub struct App {
    pub tree: Tree,
    pub root_path: PathBuf,
    pub current_dir: usize,
    pub expanded: HashSet<usize>,
    pub selected: Option<usize>,
    pub prompt: Option<DeletePrompt>,
    pub zoxide: Option<ZoxidePicker>,
    pub help: bool,
    pub filter_query: String,
    pub filtering: bool,
    pub keymap: Keymap,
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
            zoxide: None,
            help: false,
            filter_query: String::new(),
            filtering: false,
            keymap: Keymap::default(),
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
        if !self.filter_query.is_empty() {
            rows.retain(|row| {
                let path = self.tree.node_path(&self.root_path, row.node_id);
                path_matches(&path.to_string_lossy(), &self.filter_query)
            });
            for index in 0..rows.len() {
                let depth = rows[index].depth;
                rows[index].is_last = rows[index + 1..]
                    .iter()
                    .find(|row| row.depth <= depth)
                    .is_none_or(|row| row.depth < depth);
            }
        }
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

    pub fn zoxide_matches(&self) -> Vec<&ZoxideEntry> {
        self.zoxide
            .as_ref()
            .map(ZoxidePicker::matches)
            .unwrap_or_default()
    }

    /// Load zoxide's directory list and keep entries inside the scanned tree.
    pub fn open_zoxide_picker(&mut self) {
        match zoxide::list_directories() {
            Ok(paths) => self.open_zoxide_picker_with(paths),
            Err(error) => self.notice = Some(format!("zoxide unavailable: {error:#}")),
        }
    }

    pub fn open_zoxide_picker_with(&mut self, paths: Vec<PathBuf>) {
        let mut seen = HashSet::new();
        let mut entries = Vec::new();
        for path in paths {
            if !seen.insert(path.clone()) {
                continue;
            }
            let node_id = zoxide::resolve(&self.tree, &self.root_path, &path);
            let label = path
                .strip_prefix(&self.root_path)
                .map(|relative| {
                    if relative.as_os_str().is_empty() {
                        "/".to_string()
                    } else {
                        format!("/{}", relative.display())
                    }
                })
                .unwrap_or_else(|_| path.display().to_string());
            entries.push(ZoxideEntry {
                node_id,
                path,
                label,
            });
        }

        if entries.is_empty() {
            self.notice = Some("No zoxide directories available".to_string());
            return;
        }
        self.zoxide = Some(ZoxidePicker {
            query: String::new(),
            entries,
            selected: 0,
        });
    }

    fn handle_zoxide_action(&mut self, action: Action) -> Outcome {
        match action {
            Action::ZoxideChar(character) => {
                if let Some(picker) = self.zoxide.as_mut() {
                    picker.query.push(character);
                    picker.clamp_selection();
                }
            }
            Action::ZoxideBackspace => {
                if let Some(picker) = self.zoxide.as_mut() {
                    picker.query.pop();
                    picker.clamp_selection();
                }
            }
            Action::ZoxideNext => {
                if let Some(picker) = self.zoxide.as_mut() {
                    let len = picker.matches().len();
                    if len > 0 {
                        picker.selected = (picker.selected + 1).min(len - 1);
                    }
                }
            }
            Action::ZoxidePrevious => {
                if let Some(picker) = self.zoxide.as_mut() {
                    picker.selected = picker.selected.saturating_sub(1);
                }
            }
            Action::ZoxideAccept => {
                let Some(picker) = self.zoxide.take() else {
                    return Outcome::Continue;
                };
                let Some(entry) = picker.selected_entry().cloned() else {
                    self.zoxide = Some(picker);
                    return Outcome::Continue;
                };
                match entry.node_id {
                    Some(id) => self.jump_to(id),
                    None => {
                        return Outcome::Rescan {
                            path: entry.path,
                            select: None,
                        };
                    }
                }
            }
            Action::ZoxideCancel => self.zoxide = None,
            _ => {}
        }
        Outcome::Continue
    }

    fn jump_to(&mut self, id: usize) {
        self.clear_filter();
        self.current_dir = id;
        self.expanded.clear();
        self.selected = None;
        self.normalize_selection();
    }

    fn handle_filter_action(&mut self, action: Action) {
        match action {
            Action::FilterChar(character) => {
                self.filter_query.push(character);
                self.normalize_selection();
            }
            Action::FilterBackspace => {
                self.filter_query.pop();
                self.normalize_selection();
            }
            Action::FilterAccept => self.filtering = false,
            Action::FilterCancel => {
                self.clear_filter();
                self.normalize_selection();
            }
            _ => {}
        }
    }

    fn clear_filter(&mut self) {
        self.filtering = false;
        self.filter_query.clear();
    }

    pub fn handle_action(&mut self, action: Action) -> Outcome {
        if self.help {
            self.help = false;
            return Outcome::Continue;
        }

        if self.filtering {
            self.handle_filter_action(action);
            return Outcome::Continue;
        }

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

        if self.zoxide.is_some() {
            return self.handle_zoxide_action(action);
        }

        self.notice = None;

        match action {
            Action::SelectNext => self.select_relative(true),
            Action::SelectPrevious => self.select_relative(false),
            Action::Expand => self.toggle_expand(),
            Action::Enter => self.enter_selected(),
            Action::Up => return self.go_up(),
            Action::SelectFirst => self.select_first(),
            Action::SelectLast => self.select_last(),
            Action::Delete => self.open_delete_prompt(),
            Action::ZoxideOpen => self.open_zoxide_picker(),
            Action::StartFilter => self.filtering = true,
            Action::ToggleHelp => self.help = true,
            Action::ConfirmDelete | Action::CancelDelete => {}
            Action::ZoxideChar(_)
            | Action::ZoxideBackspace
            | Action::ZoxideNext
            | Action::ZoxidePrevious
            | Action::ZoxideAccept
            | Action::ZoxideCancel
            | Action::FilterChar(_)
            | Action::FilterBackspace
            | Action::FilterAccept
            | Action::FilterCancel => {}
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
        self.clear_filter();
        self.current_dir = id;
        self.expanded.clear();
        self.selected = None;
        self.normalize_selection();
    }

    /// Select a node by absolute path and return to the root view. Returns
    /// false when the path is not part of this tree.
    pub fn select_path(&mut self, path: &Path) -> bool {
        let Some(id) = zoxide::resolve(&self.tree, &self.root_path, path) else {
            return false;
        };
        self.clear_filter();
        self.current_dir = ROOT_INDEX;
        self.expanded.clear();
        self.selected = Some(id);
        true
    }

    fn go_up(&mut self) -> Outcome {
        if let Some(parent) = self.tree.nodes[self.current_dir].parent {
            let left = self.current_dir;
            self.clear_filter();
            self.current_dir = parent;
            self.expanded.clear();
            self.selected = Some(left);
            self.normalize_selection();
            return Outcome::Continue;
        }
        match self.root_path.parent() {
            Some(parent) => Outcome::Rescan {
                path: parent.to_path_buf(),
                select: Some(self.root_path.clone()),
            },
            None => Outcome::Continue,
        }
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
    fn enter_on_file_is_noop_and_up_at_scan_root_rescans_parent() {
        let mut tree = synthetic_tree();
        let file = tree.add_child(0, OsString::from("file"), 100, false);
        tree.nodes[0].size = 100;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"));
        select_node(&mut app, file);

        assert_eq!(app.handle_action(Action::Enter), Outcome::Continue);
        assert_eq!(app.current_dir, ROOT_INDEX);
        assert_eq!(app.selected, Some(file));

        assert_eq!(
            app.handle_action(Action::Up),
            Outcome::Rescan {
                path: PathBuf::from("/tmp"),
                select: Some(PathBuf::from("/tmp/diskx-test")),
            }
        );

        let mut tree = synthetic_tree();
        tree.add_child(0, OsString::from("file"), 100, false);
        let mut app = App::new(tree, PathBuf::from("/"));
        assert_eq!(app.handle_action(Action::Up), Outcome::Continue);
    }

    #[test]
    fn select_path_returns_to_root_and_selects_matching_node() {
        let mut tree = synthetic_tree();
        let sub = tree.add_child(0, OsString::from("sub"), 100, true);
        let inner = tree.add_child(sub, OsString::from("inner"), 100, true);
        tree.nodes[0].size = 100;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"));
        app.current_dir = inner;

        assert!(app.select_path(Path::new("/tmp/diskx-test/sub")));

        assert_eq!(app.current_dir, ROOT_INDEX);
        assert_eq!(app.selected, Some(sub));
        assert!(!app.select_path(Path::new("/tmp/elsewhere")));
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
    fn zoxide_picker_keeps_frecency_order_dedupes_and_jumps() {
        let mut tree = synthetic_tree();
        let projects = tree.add_child(0, OsString::from("projects"), 300, true);
        let alpha = tree.add_child(projects, OsString::from("alpha"), 200, true);
        let beta = tree.add_child(projects, OsString::from("beta"), 100, true);
        tree.nodes[0].size = 300;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"));

        app.open_zoxide_picker_with(vec![
            PathBuf::from("/tmp/diskx-test/projects/beta"),
            PathBuf::from("/tmp/diskx-test/projects/alpha"),
            PathBuf::from("/tmp/elsewhere"),
            PathBuf::from("/tmp/diskx-test/projects/alpha"),
        ]);

        let picker = app.zoxide.as_ref().unwrap();
        assert_eq!(picker.entries.len(), 3);
        assert_eq!(picker.entries[0].node_id, Some(beta));
        assert_eq!(picker.entries[0].label, "/projects/beta");
        assert_eq!(picker.entries[1].node_id, Some(alpha));
        assert_eq!(picker.entries[2].node_id, None);
        assert_eq!(picker.entries[2].label, "/tmp/elsewhere");
        assert_eq!(app.current_dir, ROOT_INDEX);

        app.handle_action(Action::ZoxideChar('b'));
        assert_eq!(app.zoxide_matches().len(), 1);

        for character in "eta".chars() {
            app.handle_action(Action::ZoxideChar(character));
        }
        assert_eq!(app.zoxide_matches().len(), 1);
        assert_eq!(app.zoxide_matches()[0].node_id, Some(beta));

        for _ in 0.."beta".len() {
            app.handle_action(Action::ZoxideBackspace);
        }
        for character in "proj ap".chars() {
            app.handle_action(Action::ZoxideChar(character));
        }
        assert_eq!(app.zoxide_matches().len(), 1);
        assert_eq!(app.zoxide_matches()[0].node_id, Some(alpha));

        app.handle_action(Action::ZoxideAccept);
        assert!(app.zoxide.is_none());
        assert_eq!(app.current_dir, alpha);
    }

    #[test]
    fn zoxide_picker_outside_tree_requests_rescan() {
        let tree = synthetic_tree();
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"));
        let outside = PathBuf::from("/tmp/elsewhere");
        app.open_zoxide_picker_with(vec![outside.clone()]);

        let outcome = app.handle_action(Action::ZoxideAccept);

        assert_eq!(
            outcome,
            Outcome::Rescan {
                path: outside.clone(),
                select: None,
            }
        );
        assert!(app.zoxide.is_none());
        assert_eq!(app.current_dir, ROOT_INDEX);

        app.open_zoxide_picker_with(Vec::new());
        assert!(app.zoxide.is_none());
        assert!(
            app.notice
                .as_deref()
                .unwrap_or("")
                .contains("No zoxide directories")
        );
    }

    #[test]
    fn filter_narrows_rows_and_clears_on_cancel_or_view_change() {
        let mut tree = synthetic_tree();
        let sub = tree.add_child(0, OsString::from("sub"), 300, true);
        let alpha = tree.add_child(sub, OsString::from("alpha"), 100, true);
        let beta = tree.add_child(0, OsString::from("beta"), 200, false);
        tree.nodes[0].size = 500;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"));
        assert_eq!(row_ids(&app), vec![sub, beta]);

        app.handle_action(Action::StartFilter);
        for character in "bet".chars() {
            app.handle_action(Action::FilterChar(character));
        }
        assert!(app.filtering);
        assert_eq!(row_ids(&app), vec![beta]);
        assert_eq!(app.selected, Some(beta));

        app.handle_action(Action::FilterCancel);
        assert!(!app.filtering);
        assert_eq!(app.filter_query, "");
        assert_eq!(row_ids(&app), vec![sub, beta]);

        app.handle_action(Action::StartFilter);
        for character in "sub".chars() {
            app.handle_action(Action::FilterChar(character));
        }
        app.handle_action(Action::FilterAccept);
        assert!(!app.filtering);
        assert_eq!(row_ids(&app), vec![sub]);

        app.handle_action(Action::Enter);
        assert_eq!(app.current_dir, sub);
        assert_eq!(app.filter_query, "");
        assert_eq!(row_ids(&app), vec![alpha]);
    }

    #[test]
    fn help_toggles_and_any_action_closes_it() {
        let mut tree = synthetic_tree();
        tree.add_child(0, OsString::from("a"), 100, false);
        tree.nodes[0].size = 100;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"));
        let selected = app.selected;

        assert!(!app.help);
        assert_eq!(app.handle_action(Action::ToggleHelp), Outcome::Continue);
        assert!(app.help);

        assert_eq!(app.handle_action(Action::SelectNext), Outcome::Continue);
        assert!(!app.help);
        assert_eq!(app.selected, selected, "closing help swallows the key");
    }

    #[test]
    fn path_matches_handles_space_separated_tokens() {
        assert!(path_matches("/tmp/diskx-test/projects/alpha", "proj ap"));
        assert!(path_matches("/tmp/diskx-test/projects/alpha", " ap"));
        assert!(path_matches("/tmp/diskx-test/projects/alpha", ""));
        assert!(!path_matches("/tmp/diskx-test/projects/alpha", "ap proj"));
        assert!(!path_matches("/tmp/diskx-test/projects/alpha", "zzz"));
    }

    #[test]
    fn path_matches_requires_each_token_in_one_component() {
        let ryujinx = "/var/app/io.github.ryubing.Ryujinx/config/Ryujinx";
        assert!(!path_matches(ryujinx, "proj"));
        assert!(path_matches("/home/me/Projects/diskx", "proj"));
        assert!(path_matches("/home/me/Projects/diskx", "proj disk"));
        assert!(!path_matches("/home/me/Projects/diskx", "disk proj"));
    }

    #[test]
    fn zoxide_space_separated_keywords_match_in_order() {
        let mut tree = synthetic_tree();
        let projects = tree.add_child(0, OsString::from("projects"), 300, true);
        let alpha = tree.add_child(projects, OsString::from("alpha"), 200, true);
        tree.add_child(projects, OsString::from("beta"), 100, true);
        tree.nodes[0].size = 300;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"));
        app.open_zoxide_picker_with(vec![
            PathBuf::from("/tmp/diskx-test/projects/alpha"),
            PathBuf::from("/tmp/diskx-test/projects/beta"),
        ]);

        app.handle_action(Action::ZoxideChar('p'));
        app.handle_action(Action::ZoxideChar('r'));
        app.handle_action(Action::ZoxideChar('o'));
        app.handle_action(Action::ZoxideChar('j'));
        app.handle_action(Action::ZoxideChar(' '));
        app.handle_action(Action::ZoxideChar('a'));
        app.handle_action(Action::ZoxideChar('p'));

        assert_eq!(app.zoxide.as_ref().unwrap().query, "proj ap");
        let matches = app.zoxide_matches();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].node_id, Some(alpha));
    }

    #[test]
    fn zoxide_picker_cancel_and_no_match_keep_the_view() {
        let mut tree = synthetic_tree();
        let sub = tree.add_child(0, OsString::from("sub"), 100, true);
        tree.nodes[0].size = 100;
        let mut app = App::new(tree, PathBuf::from("/tmp/diskx-test"));

        app.open_zoxide_picker_with(vec![PathBuf::from("/tmp/diskx-test/sub")]);
        app.handle_action(Action::ZoxideChar('n'));
        app.handle_action(Action::ZoxideChar('o'));
        app.handle_action(Action::ZoxideChar('p'));
        app.handle_action(Action::ZoxideChar('e'));
        app.handle_action(Action::ZoxideAccept);
        assert!(app.zoxide.is_some(), "no match keeps the picker open");
        assert_eq!(app.current_dir, ROOT_INDEX);

        app.handle_action(Action::ZoxideCancel);
        assert!(app.zoxide.is_none());
        assert_eq!(app.current_dir, ROOT_INDEX);
        assert_eq!(app.selected, Some(sub));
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
