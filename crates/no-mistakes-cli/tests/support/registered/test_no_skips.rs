use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::rules::test_no_skips::check_prepared;
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
use no_mistakes_core::config::v2::load_v2_config;
use no_mistakes_core::diagnostics::InvocationObserver;
use no_mistakes_rules_testing::test_no_skips::{scan_source, Options};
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

#[test]
fn external_glob_fails_strict_check() {
    let root = fixture_root("rust-modules");
    let config = load_v2_config(&root, Some(Path::new("partial.yml"))).expect("load config");
    let files = load_fixture_files(&root, &["src/glob_external.rs"]);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let err = check_prepared(&root, &config, &files, &sources, None, false)
        .expect_err("strict mode should report unrecognized external glob");
    assert!(err.to_string().contains("external_unknown::*"), "{err}");
}

#[test]
fn cargo_submodule_does_not_fall_back_to_parent_dir_decoy() {
    let root = fixture_root("cargo-targets");
    let config = load_v2_config(&root, Some(Path::new("partial.yml"))).expect("load config");
    let files = load_fixture_files(
        &root,
        &[
            "Cargo.toml",
            "src/tests/missing_sub.rs",
            "src/tests/inner/only_in_parent.rs",
        ],
    );
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let err = check_prepared(&root, &config, &files, &sources, None, false)
        .expect_err("submodule missing its child must fail instead of reading parent decoy");
    assert!(err.to_string().contains("inner::harness"), "{err}");
}

#[test]
fn cargo_target_roots_classifies_auto_targets_relative_to_root() {
    use no_mistakes_core::codebase::dependencies::graph::rust_test_facts::cargo_target_roots;
    use no_mistakes_rules_testing::test_no_skips::RustModuleRootKind;

    let root = fixture_root("cargo-targets");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[])));
    let targets = cargo_target_roots(&root, &[], &sources);

    for rel in [
        "build.rs",
        "src/lib.rs",
        "src/main.rs",
        "src/bin/tool.rs",
        "src/bin/tool/main.rs",
        "tests/integration.rs",
        "tests/integration/main.rs",
        "examples/demo.rs",
        "examples/demo/main.rs",
        "benches/perf.rs",
        "benches/perf/main.rs",
        "src/tests/mod.rs",
    ] {
        assert_eq!(
            targets.classify(&root.join(rel)),
            RustModuleRootKind::TargetRoot,
            "{rel}"
        );
    }
    for rel in [
        "src/tests/foo.rs",
        "src/examples/demo.rs",
        "src/benches/perf.rs",
        "src/other/bin/cli.rs",
        "tests/nested/helper.rs",
    ] {
        assert_eq!(
            targets.classify(&root.join(rel)),
            RustModuleRootKind::Standalone,
            "{rel}"
        );
    }
    assert_eq!(
        targets.classify(Path::new("/outside/tests/foo.rs")),
        RustModuleRootKind::Standalone
    );
}

#[test]
fn cross_package_mounts_share_facts_and_skip_unrelated_targets() {
    let root = fixture_root("mounts");
    let config = load_v2_config(&root, None).expect("fixture config");
    let files = load_fixture_files(
        &root,
        &[
            "Cargo.toml",
            "outer/Cargo.toml",
            "outer/src/lib.rs",
            "outer/inner/Cargo.toml",
            "outer/inner/src/lib.rs",
            "outer/inner/src/cases.rs",
            "outer/inner/src/clean.rs",
            "peer/Cargo.toml",
            "peer/src/lib.rs",
            "unrelated/Cargo.toml",
            "unrelated/src/lib.rs",
            "unrelated/src/unused.rs",
        ],
    );
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let findings = check_prepared(&root, &config, &files, &sources, None, false).expect("mounts");
    assert_eq!(findings.len(), 2);
    assert_eq!(
        sources.rust_parse_count(),
        5,
        "three roots and two selected files"
    );
}

#[test]
fn unavailable_inventory_target_keeps_read_failure() {
    let root = fixture_root("mounts");
    let config = load_v2_config(&root, None).expect("fixture config");
    // The target disappeared between discovery and the first source read.
    let files = load_fixture_files(
        &root,
        &[
            "broken/Cargo.toml",
            "broken/src/main.rs",
            "broken/src/cases.rs",
        ],
    );
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let err =
        check_prepared(&root, &config, &files, &sources, None, false).expect_err("missing target");
    assert!(
        err.to_string().contains("failed to read Rust target"),
        "{err}"
    );
}

/// `unreadable/harness.rs` is not UTF-8. It is saved under another name, so that
/// no committed module is unreadable: CodeQL can panic on one.
fn child_failures_fixture() -> (tempfile::TempDir, PathBuf) {
    let copy = crate::test_support::materialize_saved_fixture(&fixture_root("child-failures"));
    let root = copy.path().canonicalize().unwrap();
    let harness = root.join("unreadable/harness.rs");
    std::fs::rename(harness.with_extension("rs.fixture"), harness).unwrap();
    (copy, root)
}

fn child_failure_files(root: &Path) -> Vec<PathBuf> {
    load_fixture_files(
        root,
        &[
            "unreadable.rs",
            "syntax.rs",
            "clean_unreadable.rs",
            "clean_syntax.rs",
            "unreadable/harness.rs",
            "syntax/harness.rs",
            "clean_unreadable/harness.rs",
            "clean_syntax/harness.rs",
        ],
    )
}

#[test]
fn broken_child_keeps_proven_skip_in_partial_check() {
    let (_copy, root) = child_failures_fixture();
    let config = load_v2_config(&root, None).expect("fixture config");
    let files = child_failure_files(&root);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let session = AnalysisSession::disabled();
    session.enable_partial_checks();

    let findings = check_prepared(
        &root,
        &config,
        &files,
        &sources,
        Some(session.as_ref()),
        false,
    )
    .expect("partial check keeps independent findings");
    assert_eq!(findings.len(), 2, "{findings:#?}");
    for file in ["unreadable.rs", "syntax.rs"] {
        assert!(findings.iter().any(|finding| {
            finding.file == file && finding.line == 5 && finding.message.contains("proven_skip")
        }));
    }
    assert!(findings.iter().all(|finding| {
        !finding.message.contains("aliased_skip") && !finding.message.contains("non_test_helper")
    }));

    let failures = session.check_failures();
    assert_eq!(failures.len(), 2, "{failures:#?}");
    assert!(failures.iter().any(|failure| {
        failure.file.as_deref() == Some(Path::new("unreadable.rs"))
            && failure
                .message
                .contains("failed to read Rust module `harness`")
    }));
    assert!(failures.iter().any(|failure| {
        failure.file.as_deref() == Some(Path::new("syntax.rs"))
            && failure
                .message
                .contains("failed to parse Rust module `harness`")
    }));
}

#[test]
fn broken_child_keeps_strict_errors() {
    let (_copy, root) = child_failures_fixture();
    for (selected, expected) in [
        ("unreadable.rs", "failed to read Rust module `harness`"),
        ("syntax.rs", "failed to parse Rust module `harness`"),
    ] {
        let config = load_v2_config(&root, None).expect("fixture config");
        let files = load_fixture_files(&root, &[selected]);
        let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
        let err = check_prepared(&root, &config, &files, &sources, None, false)
            .expect_err("strict check reports the broken child");
        assert!(err.to_string().contains(expected), "{err}");
    }
}

#[test]
fn unreadable_cargo_toml_reports_manifest_failure() {
    let base = fixture_root("unreadable-cargo-toml");
    let root = base.join("fixture");
    let config = load_v2_config(&root, None).expect("fixture config");
    let files = load_fixture_files(&root, &["Cargo.toml", "src/lib.rs"]);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let err = check_prepared(&root, &config, &files, &sources, None, false)
        .expect_err("unreadable Cargo.toml must fail strict check");
    assert!(
        err.to_string()
            .contains("failed to read Cargo manifest `Cargo.toml`"),
        "{err}"
    );

    let session = AnalysisSession::disabled();
    session.enable_partial_checks();
    let findings = check_prepared(
        &root,
        &config,
        &files,
        &sources,
        Some(session.as_ref()),
        false,
    )
    .unwrap();
    assert!(findings.is_empty(), "{findings:?}");
    let failures = session.check_failures();
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0]
        .message
        .contains("failed to read Cargo manifest `Cargo.toml`"));

    // Non-Rust files selected alongside Rust must not inherit a Cargo manifest gap.
    let mixed_config: no_mistakes_core::config::v2::NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: test-no-skips\n    scope: repository\n    include:\n      - src/**/*.rs\n      - pkg/**/*.go\n",
    )
    .expect("mixed config");
    let mixed_files = load_fixture_files(&root, &["Cargo.toml", "src/lib.rs", "pkg/ok_test.go"]);
    let mixed_sources = SourceStore::new(Arc::new(FileInventory::from_paths(&mixed_files)));
    let mixed_session = AnalysisSession::disabled();
    mixed_session.enable_partial_checks();
    let mixed_findings = check_prepared(
        &root,
        &mixed_config,
        &mixed_files,
        &mixed_sources,
        Some(mixed_session.as_ref()),
        false,
    )
    .unwrap();
    assert!(mixed_findings.is_empty(), "{mixed_findings:?}");
    let mixed_failures = mixed_session.check_failures();
    assert_eq!(mixed_failures.len(), 1, "{mixed_failures:?}");
    assert_eq!(
        mixed_failures[0].file.as_deref(),
        Some(Path::new("src/lib.rs"))
    );

    let clean = base.join("clean");
    let clean_config = load_v2_config(&clean, None).expect("clean fixture config");
    let clean_files = load_fixture_files(&clean, &["Cargo.toml", "src/lib.rs"]);
    let clean_sources = SourceStore::new(Arc::new(FileInventory::from_paths(&clean_files)));
    let clean_session = AnalysisSession::disabled();
    clean_session.enable_partial_checks();
    let clean_findings = check_prepared(
        &clean,
        &clean_config,
        &clean_files,
        &clean_sources,
        Some(clean_session.as_ref()),
        false,
    )
    .unwrap();
    assert!(clean_findings.is_empty(), "{clean_findings:?}");
    assert!(clean_session.check_failures().is_empty());
}
