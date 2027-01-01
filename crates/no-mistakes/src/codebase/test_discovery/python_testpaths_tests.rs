use super::{record, LinkedInputs};
use std::path::{Path, PathBuf};

type TestPaths = Vec<(PathBuf, Vec<PathBuf>)>;

fn scan(base: &str, pattern: &str) -> (usize, TestPaths) {
    let root = PathBuf::from("/repo");
    let link = root.join("app/alias");
    let shared = root.join("shared");
    let files = [shared.join("unit/test_a.py"), shared.join("unit/test_b.py")];
    let links = LinkedInputs {
        root,
        links: [(link.clone(), shared)].into_iter().collect(),
        directory_links: [link].into_iter().collect(),
        skip: Vec::new(),
    };
    let mut paths = Vec::new();
    let before = LinkedInputs::directory_sort_count();
    record(Path::new(base), pattern, &links, &files, &mut paths);
    (LinkedInputs::directory_sort_count() - before, paths)
}

#[test]
fn disjoint_wildcard_skips_alias_enumeration() {
    assert_eq!(scan("/repo/application", "alias/*"), (0, Vec::new()));
}

#[test]
fn wildcard_keeps_links_above_and_below_base_and_patterns_that_escape_it() {
    for (base, pattern) in [
        ("/repo/app", "alias/*"),
        ("/repo/app/alias/unit", "*.py"),
        ("/repo/other", "../app/alias/*"),
        ("/repo/a[p]p", "alias/*"),
    ] {
        let (sorts, paths) = scan(base, pattern);
        assert_eq!(sorts, 1, "{base}");
        assert!(!paths.is_empty(), "{base}");
        for (target, crossed) in paths {
            assert!(target.starts_with("/repo/shared/unit"));
            assert_eq!(crossed, [PathBuf::from("/repo/app/alias")]);
        }
    }
}
