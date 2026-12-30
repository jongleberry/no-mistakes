use super::*;
use crate::codebase::rules::test_no_duplicate_bodies;

#[test]
fn duplicate_body_caches_a_negative_directive_scan() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(
            "../../test-cases/rules/test-no-duplicate-bodies/review/directive-cache/no-directives.test.js",
        )
        .canonicalize()
        .unwrap();
    let sources = SourceStore::new(Arc::new(super::super::FileInventory::from_paths(
        std::slice::from_ref(&path),
    )));
    let comments = sources.suppressions_for_path(&path).unwrap();
    for line in [1, 2] {
        assert!(comments
            .matching(test_no_duplicate_bodies::RULE_ID, Some(line), true)
            .is_none());
    }
    assert_eq!(comments.has_javascript_directive.get(), Some(&false));
    assert!(comments.javascript.get().is_none());
}

#[path = "disable_comments_utf16_tests.rs"]
mod utf16;
