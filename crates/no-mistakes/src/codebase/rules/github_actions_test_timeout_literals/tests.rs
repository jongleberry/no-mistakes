use super::*;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/github-actions-test-timeout-literals/fixture")
            .join(name),
    )
}

#[test]
fn file_disable_checks_the_shared_header_even_when_an_allow_would_match() {
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use crate::diagnostics::InvocationObserver;
    use std::sync::Arc;

    let root = fixture("file-disabled");
    let path = root.join(".github/workflows/ci.test.mts");
    let files = std::slice::from_ref(&path);
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let observer = InvocationObserver::new(true);
    let inventory = Arc::new(FileInventory::from_paths(files));
    let sources = SourceStore::new_observed(inventory, Some(Arc::clone(&observer)));

    let findings = check_with_files_and_sources(&root, &config, files, &sources, false).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
    let work = observer.snapshot().work;
    assert_eq!(work.get("suppression.header_builds"), Some(&1));
    assert_eq!(work.get("suppression.line_index_builds"), None);
    assert_eq!(work.get("suppression.standalone_fallbacks"), None);
}

#[test]
fn deferred_suppression_still_emits_disabled_file() {
    let root = fixture("file-disabled");
    let path = root.join(".github/workflows/ci.test.mts");
    let sources = super::super::source_store_for_files(std::slice::from_ref(&path));
    let opts = compile_allow(&Options::default().allow);
    let findings = check_file(&root, &path, &opts, &sources, true);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].line, 2);
}

#[test]
fn unreadable_test_is_skipped() {
    let root = fixture("pass");
    let path = root.join(".github/workflows/missing.test.mts");
    let sources = super::super::source_store_for_files(&[]);
    let opts = compile_allow(&Options::default().allow);
    assert!(check_file(&root, &path, &opts, &sources, false).is_empty());
}
