use std::path::{Component, Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::tree::{ROOT_INDEX, Tree};

/// Read zoxide's frecency-ranked directory list.
pub fn list_directories() -> Result<Vec<PathBuf>> {
    let output = Command::new("zoxide")
        .args(["query", "-l"])
        .output()
        .context("zoxide is not installed")?;
    if !output.status.success() {
        bail!("zoxide query -l exited with {}", output.status);
    }
    Ok(parse_directory_list(&output.stdout))
}

fn parse_directory_list(bytes: &[u8]) -> Vec<PathBuf> {
    String::from_utf8_lossy(bytes)
        .lines()
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
        .collect()
}

/// Map an absolute directory path to a node, only if it lies inside the
/// scanned tree and has not been deleted.
pub fn resolve(tree: &Tree, root: &Path, path: &Path) -> Option<usize> {
    if path == root {
        return Some(ROOT_INDEX);
    }
    let relative = path.strip_prefix(root).ok()?;
    let mut current = ROOT_INDEX;
    for component in relative.components() {
        match component {
            Component::Normal(name) => {
                current = tree.nodes[current]
                    .children
                    .iter()
                    .copied()
                    .find(|&id| !tree.nodes[id].deleted && tree.nodes[id].name == name)?;
            }
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(current)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    fn tree() -> (Tree, usize, usize, usize) {
        let mut tree = Tree::new();
        tree.add_root(OsString::from("root"));
        let src = tree.add_child(0, OsString::from("src"), 100, true);
        let nested = tree.add_child(src, OsString::from("nested"), 100, true);
        let file = tree.add_child(src, OsString::from("main.rs"), 100, false);
        (tree, src, nested, file)
    }

    #[test]
    fn parses_directory_list_lines() {
        assert_eq!(
            parse_directory_list(b"/tmp/a\n/tmp/b c\n\n"),
            vec![PathBuf::from("/tmp/a"), PathBuf::from("/tmp/b c")]
        );
        assert!(parse_directory_list(b"").is_empty());
    }

    #[test]
    fn resolves_paths_inside_tree() {
        let (tree, src, nested, file) = tree();
        let root = Path::new("/scan");

        assert_eq!(resolve(&tree, root, Path::new("/scan")), Some(ROOT_INDEX));
        assert_eq!(resolve(&tree, root, Path::new("/scan/src")), Some(src));
        assert_eq!(
            resolve(&tree, root, Path::new("/scan/src/nested/")),
            Some(nested)
        );
        assert_eq!(
            resolve(&tree, root, Path::new("/scan/src/main.rs")),
            Some(file)
        );
    }

    #[test]
    fn rejects_paths_outside_tree_or_missing_components() {
        let (tree, src, _, _) = tree();
        let root = Path::new("/scan");

        assert_eq!(resolve(&tree, root, Path::new("/elsewhere")), None);
        assert_eq!(resolve(&tree, root, Path::new("/scan/missing")), None);
        assert_eq!(resolve(&tree, root, Path::new("/scan/src/..")), None);

        let mut tree = tree;
        tree.nodes[src].deleted = true;
        assert_eq!(resolve(&tree, root, Path::new("/scan/src")), None);
    }
}
