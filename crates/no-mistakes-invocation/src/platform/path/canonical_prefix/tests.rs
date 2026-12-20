use super::*;
use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Default)]
struct TestCache(RefCell<HashMap<PathBuf, PathBuf>>);

impl PrefixCache for TestCache {
    fn get(&self, dir: &Path) -> Option<PathBuf> {
        self.0.borrow().get(dir).cloned()
    }

    fn insert_if_absent(&self, lexical: PathBuf, canonical: PathBuf) {
        self.0.borrow_mut().entry(lexical).or_insert(canonical);
    }
}

fn canonical_alias_direct(path: &Path, normalized: &Path) -> Option<PathBuf> {
    path.canonicalize()
        .ok()
        .map(|real| super::super::normalize_os_path(&real))
        .filter(|real| real != normalized)
}

fn fixture_dir(segments: &[&str]) -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("fixtures");
    for segment in segments {
        path.push(segment);
    }
    path
}

#[test]
fn sibling_files_reuse_a_verified_parent_prefix() {
    let root = super::super::normalize_os_path(
        &fixture_dir(&["parser-count", "signature-impact"])
            .canonicalize()
            .unwrap(),
    );
    let first = root.join("consumer.mts");
    let second = root.join("utils.mts");
    let upper = root.join("UTILS.MTS");
    let cache = TestCache::default();
    let mut calls = 0usize;
    let reuse = super::super::metadata_proves_path_spelling();

    let first_alias = cached_alias(&cache, &first, &first, || calls += 1);
    assert_eq!(first_alias, canonical_alias_direct(&first, &first));
    assert_eq!(calls, 1);

    let second_alias = cached_alias(&cache, &second, &second, || calls += 1);
    assert_eq!(second_alias, canonical_alias_direct(&second, &second));
    assert_eq!(calls, if reuse { 1 } else { 2 });

    // On case-insensitive hosts (macOS/Windows), a differently cased sibling must
    // still canonicalize so the true directory-entry spelling is returned.
    let before = calls;
    let upper_alias = cached_alias(&cache, &upper, &upper, || calls += 1);
    assert_eq!(upper_alias, canonical_alias_direct(&upper, &upper));
    assert_eq!(calls - before, usize::from(!reuse));
}

fn assert_real_symlink(link: &Path) -> bool {
    let is_link = std::fs::symlink_metadata(link).is_ok_and(|meta| meta.file_type().is_symlink());
    if cfg!(unix) {
        assert!(
            is_link,
            "expected {} to be checked out as a real symlink",
            link.display()
        );
    }
    is_link
}

#[test]
fn symlink_parent_alias_matches_full_canonicalize() {
    let root = fixture_dir(&["tsconfig", "symlink-workspace"]);
    let link = root.join("link");
    let is_link = assert_real_symlink(&link);
    let lexical = super::super::normalize_os_path(&root.join("link").join("src").join("value.ts"));
    let sibling = super::super::normalize_os_path(&root.join("link").join("src").join("entry.ts"));
    let missing = lexical.with_file_name("missing.ts");
    let cache = TestCache::default();
    let mut calls = 0usize;

    let mut aliases = Vec::new();
    for path in [&link, &lexical, &sibling, &missing] {
        let normalized = super::super::normalize_os_path(path);
        let alias = cached_alias(&cache, path, &normalized, || calls += 1);
        assert_eq!(alias, canonical_alias_direct(path, &normalized), "{path:?}");
        aliases.push(alias);
    }

    if is_link {
        let real_root = super::super::normalize_os_path(&root.join("real").canonicalize().unwrap());
        assert_eq!(aliases[0], Some(real_root.clone()));
        assert_eq!(aliases[1], Some(real_root.join("src").join("value.ts")));
        assert_eq!(aliases[2], Some(real_root.join("src").join("entry.ts")));
        assert_eq!(aliases[3], None);
    }

    if super::super::metadata_proves_path_spelling() {
        assert!(calls < 4, "prefix reuse should skip a sibling canonicalize");
    } else {
        assert_eq!(calls, 4);
    }
}

#[test]
fn rejected_suffix_falls_back_to_canonicalize() {
    let root = super::super::normalize_os_path(
        &fixture_dir(&["tsconfig", "symlink-workspace"])
            .canonicalize()
            .unwrap(),
    );
    let is_link = assert_real_symlink(&root.join("link"));
    let cache = TestCache::default();
    let mut calls = 0usize;
    let reuse = super::super::metadata_proves_path_spelling();

    let real_entry = root.join("real").join("src").join("entry.ts");
    let primed = cached_alias(&cache, &real_entry, &real_entry, || calls += 1);
    assert_eq!(primed, None);
    assert_eq!(calls, 1);

    // Control: NotFound under a verified prefix skips canonicalize where reuse is enabled.
    let before = calls;
    let missing = root.join("real").join("src").join("missing.ts");
    assert_eq!(
        cached_alias(&cache, &missing, &missing, || calls += 1),
        None
    );
    assert_eq!(calls - before, usize::from(!reuse));

    // Symlink in suffix under verified root must fall back to canonicalize.
    let before = calls;
    let link_entry = root.join("link").join("src").join("entry.ts");
    let link_alias = cached_alias(&cache, &link_entry, &link_entry, || calls += 1);
    assert_eq!(calls - before, 1);
    assert_eq!(link_alias, canonical_alias_direct(&link_entry, &link_entry));
    if is_link {
        assert_eq!(link_alias, Some(real_entry));
    }

    // ParentDir (`..`) under verified link/src must fall back to canonicalize.
    let before = calls;
    let parent_dot = root
        .join("link")
        .join("src")
        .join("..")
        .join("src")
        .join("value.ts");
    let parent_norm = super::super::normalize_os_path(&parent_dot);
    let dot_alias = cached_alias(&cache, &parent_dot, &parent_norm, || calls += 1);
    assert_eq!(calls - before, 1);
    assert_eq!(dot_alias, canonical_alias_direct(&parent_dot, &parent_norm));
    if is_link {
        assert_eq!(
            dot_alias,
            Some(root.join("real").join("src").join("value.ts"))
        );
    }

    // Non-NotFound IO errors (ENOTDIR, ENAMETOOLONG) under verified real/src must fall back.
    let not_dir = root
        .join("real")
        .join("src")
        .join("value.ts")
        .join("nested.ts");
    let too_long = root.join("real").join("src").join("a".repeat(300));
    for rejected in [not_dir, too_long] {
        let before = calls;
        let alias = cached_alias(&cache, &rejected, &rejected, || calls += 1);
        assert_eq!(calls - before, 1, "{rejected:?}");
        assert_eq!(alias, None, "{rejected:?}");
    }
}
