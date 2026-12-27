use super::*;

mod coverage;
mod fixture_config;
mod prepared_inputs;
mod source_session;
mod standalone;

#[cfg(feature = "test-instrumentation")]
#[test]
fn duplicate_body_standalone_filesystem_rules_share_comment_and_body_parse() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-duplicate-bodies/review/comments")
        .canonicalize()
        .unwrap();
    crate::ast::begin_parse_count(&root);
    let findings = run_filesystem_rules(&root, None).unwrap();
    let counts = crate::ast::finish_parse_count(&root);
    assert!(findings
        .iter()
        .any(|finding| finding.rule == "test-no-duplicate-bodies"));
    assert_eq!(
        counts.get(&root.join("comments.test.js")),
        Some(&1),
        "{counts:?}"
    );
}
