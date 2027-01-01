use super::*;

#[test]
fn nested_jest_filter_uses_declared_root() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &no_mistakes_invocation::RepoPath::resolve_os_path(
            Path::new(env!("CARGO_MANIFEST_DIR")),
            "../../test-cases/codebase-analysis/review-163/fixture",
        ),
    );
    let filter = test_filter_from_configs(
        &root,
        &[ConfigFile {
            path: no_mistakes_invocation::RepoPath::resolve_os_path(&root, "config/jest.config.js"),
            runner: super::super::discovery::Runner::Jest,
        }],
        None,
        true,
    )
    .unwrap();
    assert!(filter.is_match("tests/login.check.ts"));
    assert!(!filter.is_match("config/tests/login.check.ts"));
}
