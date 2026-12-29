use super::read;
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
use no_mistakes_invocation::RepoPath;
use std::path::Path;
use std::sync::Arc;

#[test]
fn baseline_errors_distinguish_a_missing_root_from_malformed_json() {
    let root = no_mistakes_core::test_support::rule_fixture_root("postgres-catalog-counts");
    let file = Path::new("invalid-baseline/malformed.json");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[
        RepoPath::resolve_os_path(&root, "invalid-baseline/malformed.json"),
    ])));

    let missing_root = read(
        &RepoPath::resolve_os_path(&root, "missing-root"),
        &sources,
        file,
    )
    .unwrap_err();
    assert_eq!(missing_root.to_string(), "resolve repository root");

    let malformed = read(&root, &sources, file).unwrap_err();
    assert!(malformed
        .to_string()
        .starts_with("read postgres-catalog-counts baseline invalid-baseline"));
    assert!(format!("{malformed:#}").contains("line 1 column"));
}
