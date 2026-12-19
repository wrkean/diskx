use std::ffi::OsString;
use std::fs;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail};

pub const ROOT_INDEX: usize = 0;

#[derive(Debug, Clone)]
pub struct Node {
    pub name: OsString,
    pub size: u64,
    pub is_dir: bool,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub deleted: bool,
}

#[derive(Debug, Default)]
pub struct Tree {
    pub nodes: Vec<Node>,
    pub unreadable: u64,
}

impl Tree {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_root(&mut self, name: OsString) -> usize {
        assert!(
            self.nodes.is_empty(),
            "root must be the first node inserted into the arena"
        );
        self.nodes.push(Node {
            name,
            size: 0,
            is_dir: true,
            parent: None,
            children: Vec::new(),
            deleted: false,
        });
        ROOT_INDEX
    }

    pub fn add_child(
        &mut self,
        parent: usize,
        name: OsString,
        size: u64,
        is_dir: bool,
    ) -> usize {
        let id = self.nodes.len();
        self.nodes.push(Node {
            name,
            size,
            is_dir,
            parent: Some(parent),
            children: Vec::new(),
            deleted: false,
        });
        self.nodes[parent].children.push(id);
        id
    }

    pub fn sort_children_by_size_desc(&mut self, parent: usize) {
        let mut children = std::mem::take(&mut self.nodes[parent].children);
        children.sort_by(|&a, &b| self.nodes[b].size.cmp(&self.nodes[a].size));
        self.nodes[parent].children = children;
    }

    pub fn depth(&self, id: usize) -> usize {
        let mut depth = 0;
        let mut current = self.nodes[id].parent;
        while let Some(parent) = current {
            depth += 1;
            current = self.nodes[parent].parent;
        }
        depth
    }

    pub fn node_path(&self, root_path: &Path, id: usize) -> PathBuf {
        let mut parts = Vec::new();
        let mut current = id;
        while let Some(parent) = self.nodes[current].parent {
            parts.push(self.nodes[current].name.clone());
            current = parent;
        }
        parts.reverse();

        let mut path = root_path.to_path_buf();
        for part in parts {
            path.push(part);
        }
        path
    }

    /// Remove `id` from disk and mark it deleted, subtracting its size from all
    /// ancestors. On failure the tree is left untouched.
    pub fn delete_node(&mut self, root_path: &Path, id: usize) -> Result<()> {
        if id == ROOT_INDEX {
            bail!("refusing to delete the scan root");
        }
        let Some(node) = self.nodes.get(id) else {
            bail!("refusing to delete unknown node");
        };
        if node.deleted {
            bail!("item was already deleted");
        }

        let path = self.node_path(root_path, id);
        if path == Path::new("/") {
            bail!("refusing to delete /");
        }
        let relative = path
            .strip_prefix(root_path)
            .map_err(|_| anyhow::anyhow!("refusing to delete path outside scanned tree"))?;
        if relative.as_os_str().is_empty()
            || !relative
                .components()
                .all(|component| matches!(component, Component::Normal(_)))
        {
            bail!(
                "refusing to delete path outside scanned tree: {}",
                path.display()
            );
        }

        let metadata = fs::symlink_metadata(&path)
            .with_context(|| format!("cannot inspect {}", path.display()))?;
        if metadata.is_dir() {
            fs::remove_dir_all(&path)
                .with_context(|| format!("failed to remove directory {}", path.display()))?;
        } else {
            fs::remove_file(&path)
                .with_context(|| format!("failed to remove file {}", path.display()))?;
        }

        let size = self.nodes[id].size;
        self.nodes[id].deleted = true;

        let mut ancestor = self.nodes[id].parent;
        while let Some(parent) = ancestor {
            self.nodes[parent].size = self.nodes[parent].size.saturating_sub(size);
            ancestor = self.nodes[parent].parent;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn write_file(path: &Path, bytes: usize) {
        fs::write(path, vec![b'x'; bytes]).unwrap();
    }

    #[test]
    fn delete_subtracts_size_from_all_ancestors_and_marks_node() {
        let temp = tempdir().unwrap();
        let nested = temp.path().join("nested");
        fs::create_dir(&nested).unwrap();
        let file = nested.join("big.bin");
        write_file(&file, 32 * 1024);

        let mut tree = crate::scan::scan(temp.path()).unwrap();
        let root_size_before = tree.nodes[0].size;
        let child_id = tree.nodes[0].children[0];
        let file_id = tree.nodes[child_id].children[0];
        assert!(tree.nodes[file_id].size > 0);
        let file_size = tree.nodes[file_id].size;

        tree.delete_node(temp.path(), file_id).unwrap();

        assert!(!file.exists());
        assert!(tree.nodes[file_id].deleted);
        assert_eq!(tree.nodes[file_id].size, file_size);
        assert_eq!(tree.nodes[child_id].size, 0);
        assert_eq!(tree.nodes[0].size, root_size_before - file_size);
    }

    #[test]
    fn delete_refuses_root() {
        let temp = tempdir().unwrap();
        let file = temp.path().join("keep.txt");
        write_file(&file, 100);
        let mut tree = crate::scan::scan(temp.path()).unwrap();

        let result = tree.delete_node(temp.path(), 0);

        assert!(result.is_err());
        assert!(!tree.nodes[0].deleted);
        assert!(file.exists());
    }

    #[test]
    fn delete_refuses_paths_escaping_scan_root() {
        let temp = tempdir().unwrap();
        let outside = temp.path().parent().unwrap().join("diskx-outside-test");
        let mut tree = Tree::new();
        tree.add_root(OsString::from("root"));
        let escape = tree.add_child(0, OsString::from(".."), 1, false);

        let result = tree.delete_node(temp.path(), escape);

        assert!(result.is_err());
        assert!(!tree.nodes[escape].deleted);
        assert!(!outside.exists());
    }

    #[test]
    fn delete_failure_leaves_node_and_ancestor_sizes_intact() {
        let temp = tempdir().unwrap();
        let file = temp.path().join("gone-first.txt");
        write_file(&file, 8 * 1024);
        let mut tree = crate::scan::scan(temp.path()).unwrap();
        let root_size = tree.nodes[0].size;
        let id = tree.nodes[0].children[0];
        let size = tree.nodes[id].size;
        fs::remove_file(&file).unwrap();

        let result = tree.delete_node(temp.path(), id);

        assert!(result.is_err());
        assert!(!tree.nodes[id].deleted);
        assert_eq!(tree.nodes[0].size, root_size);
        assert_eq!(tree.nodes[id].size, size);
    }

    #[test]
    fn delete_symlink_removes_link_not_target() {
        let temp = tempdir().unwrap();
        let target = temp.path().join("target.txt");
        write_file(&target, 16 * 1024);
        let link = temp.path().join("link");
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let mut tree = crate::scan::scan(temp.path()).unwrap();
        let link_id = tree
            .nodes[0]
            .children
            .iter()
            .copied()
            .find(|&id| tree.nodes[id].name == "link")
            .unwrap();
        let link_size = tree.nodes[link_id].size;
        let root_before = tree.nodes[0].size;

        tree.delete_node(temp.path(), link_id).unwrap();

        assert!(!link.exists());
        assert!(target.exists());
        assert_eq!(fs::read(&target).unwrap().len(), 16 * 1024);
        assert_eq!(tree.nodes[0].size, root_before - link_size);
    }
}
