use super::scopes::{selector_skipped_paths, FileCommentScope};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[test]
fn owns_one_copy_of_each_distinct_nonempty_selector_set() {
    let first = PathBuf::from("first.ts");
    let path_storage = first.as_os_str().as_encoded_bytes().as_ptr();
    let duplicate = String::from("postgres-no-offset");
    fn scope(rules: [&str; 2]) -> FileCommentScope<'_> {
        FileCommentScope {
            selector_skipped: rules.into_iter().collect(),
            ..Default::default()
        }
    }
    let paths = selector_skipped_paths(
        [
            (
                first,
                scope(["postgres-no-offset", "postgres-explicit-columns"]),
            ),
            (
                "second.ts".into(),
                scope(["postgres-explicit-columns", &duplicate]),
            ),
            (
                "other.ts".into(),
                scope(["postgres-no-offset", "postgres-lock-reason"]),
            ),
            ("empty.ts".into(), FileCommentScope::default()),
        ]
        .into(),
    );
    drop(duplicate);

    assert_eq!(paths.len(), 3);
    let (path, rules) = paths.get_key_value(Path::new("first.ts")).unwrap();
    assert_eq!(path.as_os_str().as_encoded_bytes().as_ptr(), path_storage);
    assert!(Arc::ptr_eq(rules, &paths[Path::new("second.ts")]));
    assert!(rules.contains("postgres-no-offset"));
    assert!(rules.contains("postgres-explicit-columns"));
    let different = &paths[Path::new("other.ts")];
    assert!(!Arc::ptr_eq(rules, different));
    assert!(different.contains("postgres-lock-reason"));
    assert!(!different.contains("postgres-explicit-columns"));
}
