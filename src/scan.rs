use std::collections::HashSet;
use std::ffi::OsString;
use std::fs::{self, ReadDir};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use anyhow::{Result, bail};

use crate::tree::{ROOT_INDEX, Tree};

pub const PROGRESS_EVERY: u64 = 128;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScanProgress {
    pub items: u64,
    pub unreadable: u64,
}

#[cfg(test)]
pub fn scan(root_path: &Path) -> Result<Tree> {
    scan_with_progress(root_path, |_| {})
}

pub fn scan_with_progress<F>(root_path: &Path, mut on_progress: F) -> Result<Tree>
where
    F: FnMut(ScanProgress),
{
    let root_metadata = fs::metadata(root_path)?;
    if !root_metadata.is_dir() {
        bail!("{} is not a directory", root_path.display());
    }

    let root_name = root_path
        .file_name()
        .map_or_else(|| OsString::from("/"), OsString::from);
    let mut tree = Tree::new();
    tree.add_root(root_name);

    let mut seen = HashSet::new();
    let mut progress = ScanProgress::default();

    match fs::read_dir(root_path) {
        Ok(entries) => {
            scan_entries(
                entries,
                root_path,
                ROOT_INDEX,
                root_metadata.dev(),
                &mut tree,
                &mut seen,
                &mut progress,
                &mut on_progress,
            );
            tree.sort_children_by_size_desc(ROOT_INDEX);
        }
        Err(_) => {
            progress.unreadable += 1;
        }
    }

    tree.unreadable = progress.unreadable;
    on_progress(progress);
    Ok(tree)
}

#[allow(clippy::too_many_arguments)]
fn scan_entries<F>(
    entries: ReadDir,
    dir_path: &Path,
    dir_id: usize,
    root_dev: u64,
    tree: &mut Tree,
    seen: &mut HashSet<(u64, u64)>,
    progress: &mut ScanProgress,
    on_progress: &mut F,
) where
    F: FnMut(ScanProgress),
{
    for entry_result in entries {
        progress.items += 1;
        let report = progress.items.is_multiple_of(PROGRESS_EVERY);

        let entry = match entry_result {
            Ok(entry) => entry,
            Err(_) => {
                progress.unreadable += 1;
                if report {
                    on_progress(*progress);
                }
                continue;
            }
        };
        let path = dir_path.join(entry.file_name());
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(_) => {
                progress.unreadable += 1;
                if report {
                    on_progress(*progress);
                }
                continue;
            }
        };

        if metadata.is_dir() {
            if metadata.dev() != root_dev {
                if report {
                    on_progress(*progress);
                }
                continue;
            }
            let entries = match fs::read_dir(&path) {
                Ok(entries) => entries,
                Err(_) => {
                    progress.unreadable += 1;
                    if report {
                        on_progress(*progress);
                    }
                    continue;
                }
            };
            let child_id = tree.add_child(dir_id, entry.file_name(), 0, true);
            scan_entries(
                entries,
                &path,
                child_id,
                root_dev,
                tree,
                seen,
                progress,
                on_progress,
            );
            let size = tree.nodes[child_id]
                .children
                .iter()
                .filter(|&&child| !tree.nodes[child].deleted)
                .map(|&child| tree.nodes[child].size)
                .sum();
            tree.nodes[child_id].size = size;
            tree.sort_children_by_size_desc(child_id);
        } else {
            let key = (metadata.dev(), metadata.ino());
            let size = if seen.insert(key) {
                metadata.blocks() * 512
            } else {
                0
            };
            tree.add_child(dir_id, entry.file_name(), size, false);
        }

        if report {
            on_progress(*progress);
        }
    }

    let size = tree.nodes[dir_id]
        .children
        .iter()
        .map(|&child| tree.nodes[child].size)
        .sum();
    tree.nodes[dir_id].size = size;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::tempdir;

    fn disk_usage(path: &Path) -> u64 {
        fs::symlink_metadata(path).unwrap().blocks() * 512
    }

    #[test]
    fn scan_counts_files_nested_dirs_and_hardlink_once() {
        let temp = tempdir().unwrap();
        let first = temp.path().join("first.bin");
        let second = temp.path().join("second.bin");
        let nested_dir = temp.path().join("nested");
        fs::create_dir(&nested_dir).unwrap();
        let nested = nested_dir.join("inside.bin");
        fs::write(&first, vec![b'a'; 20_000]).unwrap();
        fs::write(&second, vec![b'b'; 12_000]).unwrap();
        fs::write(&nested, vec![b'c'; 9_000]).unwrap();
        let hardlink = temp.path().join("hardlink.bin");
        fs::hard_link(&first, &hardlink).unwrap();
        let link = temp.path().join("symlink");
        std::os::unix::fs::symlink(&first, &link).unwrap();

        let tree = scan(temp.path()).unwrap();

        let first_size = disk_usage(&first);
        let second_size = disk_usage(&second);
        let nested_size = disk_usage(&nested);
        let link_size = disk_usage(&link);
        assert!(first_size > 0);
        assert_eq!(tree.unreadable, 0);
        assert_eq!(
            tree.nodes[0].size,
            first_size + second_size + nested_size + link_size
        );

        let find = |name: &str| {
            tree.nodes[0]
                .children
                .iter()
                .copied()
                .find(|&id| tree.nodes[id].name == name)
                .unwrap()
        };
        let first_id = find("first.bin");
        let hardlink_id = find("hardlink.bin");
        let link_id = find("symlink");
        let nested_id = find("nested");

        assert_eq!(
            tree.nodes[first_id].size + tree.nodes[hardlink_id].size,
            first_size
        );
        assert!(
            tree.nodes[first_id].size == first_size || tree.nodes[hardlink_id].size == first_size
        );
        assert_eq!(tree.nodes[link_id].size, link_size);
        assert!(!tree.nodes[link_id].is_dir);
        assert_eq!(tree.nodes[nested_id].size, nested_size);
        assert_eq!(tree.nodes[nested_id].children.len(), 1);
        assert_eq!(tree.nodes[first_id].parent, Some(0));
    }

    #[test]
    fn scan_sorts_children_by_size_descending() {
        let temp = tempdir().unwrap();
        fs::write(temp.path().join("small"), vec![b's'; 1_000]).unwrap();
        fs::write(temp.path().join("large"), vec![b'l'; 60_000]).unwrap();

        let tree = scan(temp.path()).unwrap();

        let sizes: Vec<u64> = tree.nodes[0]
            .children
            .iter()
            .map(|&child| tree.nodes[child].size)
            .collect();
        assert!(sizes.windows(2).all(|pair| pair[0] >= pair[1]));
        assert_eq!(tree.nodes[tree.nodes[0].children[0]].name, "large");
    }

    #[test]
    fn scan_skips_unreadable_directory_and_counts_it() {
        let temp = tempdir().unwrap();
        let readable = temp.path().join("ok.txt");
        fs::write(&readable, b"ok").unwrap();
        let locked = temp.path().join("locked");
        fs::create_dir(&locked).unwrap();
        fs::write(locked.join("hidden.txt"), vec![b'h'; 4_000]).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();

        if fs::read_dir(&locked).is_ok() {
            // Privileged user (e.g. root) can still read the directory.
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
            return;
        }

        let tree = scan(temp.path());
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
        let tree = tree.unwrap();

        assert_eq!(tree.unreadable, 1);
        assert_eq!(tree.nodes[0].children.len(), 1);
        assert_eq!(tree.nodes[tree.nodes[0].children[0]].name, "ok.txt");
    }

    #[test]
    fn scan_reports_progress_items() {
        let temp = tempdir().unwrap();
        for index in 0..3 {
            fs::write(temp.path().join(format!("file-{index}")), vec![b'x'; 1_000]).unwrap();
        }
        let mut reports = Vec::new();

        let tree = scan_with_progress(temp.path(), |progress| reports.push(progress)).unwrap();

        assert!(!tree.nodes[0].children.is_empty());
        assert_eq!(reports.last().copied().unwrap().items, 3);
        assert_eq!(tree.unreadable, 0);
    }

    #[test]
    fn scan_rejects_non_directory_root() {
        let temp = tempdir().unwrap();
        let file = temp.path().join("file");
        fs::write(&file, b"x").unwrap();

        assert!(scan(&file).is_err());
        assert!(scan(&temp.path().join("does-not-exist")).is_err());
    }
}
