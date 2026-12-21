use super::{check_prepared, scan_source, Options};
use crate::codebase::ts_source::{FileInventory, SourceStore};
use crate::config::v2::load_v2_config;
use crate::diagnostics::InvocationObserver;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn fixture_root(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-skips")
        .join(name)
        .canonicalize()
        .expect("saved test-no-skips fixture should exist")
}

fn load_fixture_files(root: &Path, rels: &[&str]) -> Vec<PathBuf> {
    rels.iter().map(|rel| root.join(rel)).collect()
}

#[test]
fn shared_module_is_parsed_once_across_selected_files() {
    let root = fixture_root("shared-module-cache");
    let config = load_v2_config(&root, None).expect("load fixture config");
    let files = load_fixture_files(
        &root,
        &["shared_shim.rs", "tests_a.rs", "tests_b.rs", "tests_c.rs"],
    );
    let observer = InvocationObserver::new(true);
    let sources = SourceStore::new_observed(
        Arc::new(FileInventory::from_paths(&files)),
        Some(Arc::clone(&observer)),
    );

    let findings =
        check_prepared(&root, &config, &files, &sources, None, false).expect("check should pass");
    let finding_files: Vec<&str> = findings.iter().map(|f| f.file.as_str()).collect();
    assert_eq!(
        finding_files,
        vec!["tests_a.rs", "tests_b.rs", "tests_c.rs"]
    );
    assert_eq!(
        sources.rust_parse_count(),
        4,
        "expected 3 test files + 1 shared module parsed once each"
    );
    assert_eq!(observer.snapshot().work.get("rust.syn_parses"), Some(&4));

    let second =
        check_prepared(&root, &config, &files, &sources, None, false).expect("second check");
    assert_eq!(second.len(), 3);
    assert_eq!(
        sources.rust_parse_count(),
        4,
        "subsequent checks on the same SourceStore must reuse parsed module facts"
    );
}

#[test]
fn normalized_path_cycle_does_not_recurse_infinitely() {
    let root = fixture_root("cycle");
    let config = load_v2_config(&root, None).expect("load fixture config");
    let files = load_fixture_files(&root, &["src/lib.rs", "src/helper.rs"]);
    let observer = InvocationObserver::new(true);
    let sources = SourceStore::new_observed(
        Arc::new(FileInventory::from_paths(&files)),
        Some(Arc::clone(&observer)),
    );

    let findings =
        check_prepared(&root, &config, &files, &sources, None, false).expect("check should pass");
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].file, "src/lib.rs");
    assert!(
        findings[0].message.contains("ignored_after_cycle"),
        "{}",
        findings[0].message
    );
    assert_eq!(
        sources.rust_parse_count(),
        2,
        "expected src/lib.rs and src/helper.rs parsed once each"
    );
}

#[test]
fn same_module_file_in_separate_branches_is_parsed_once() {
    let root = fixture_root("rust-modules");
    let config = load_v2_config(&root, None).expect("load fixture config");
    let files = load_fixture_files(&root, &["src/branches.rs", "src/shared_harness.rs"]);
    let observer = InvocationObserver::new(true);
    let sources = SourceStore::new_observed(
        Arc::new(FileInventory::from_paths(&files)),
        Some(Arc::clone(&observer)),
    );

    let findings =
        check_prepared(&root, &config, &files, &sources, None, false).expect("check should pass");
    let messages: Vec<&str> = findings.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(findings.len(), 2, "{findings:#?}");
    assert!(messages
        .iter()
        .any(|msg| msg.contains("ignored_first_branch")));
    assert!(messages
        .iter()
        .any(|msg| msg.contains("ignored_second_branch")));
    assert!(messages
        .iter()
        .all(|msg| !msg.contains("non_test_second_branch")));
    assert_eq!(
        sources.rust_parse_count(),
        2,
        "expected src/branches.rs and src/shared_harness.rs parsed once each"
    );
    assert_eq!(observer.snapshot().work.get("rust.syn_parses"), Some(&2));
}

#[test]
fn scan_source_handles_single_rust_file() {
    let root = fixture_root("shared-module-cache");
    let path = root.join("shared_shim.rs");
    let source = std::fs::read_to_string(&path).expect("read saved fixture");
    let findings = scan_source("shared_shim.rs", &path, &source, &Options::default())
        .expect("single-file scan should succeed on Rust module without skips");
    assert!(findings.is_empty(), "{findings:#?}");
}
