use crate::registration::quality::rust_manifest::rust_combined::selection::{
    add_inline_allows_work, add_inline_tests_work, add_max_lines_work, is_excluded,
};
use crate::registration::quality::rust_manifest::rust_combined::{
    diagnostics_with_files_and_sources, scan, RustWork, DEFAULT_TEST_MAX, RUST_MAX_LINES_PER_FILE,
    RUST_NO_INLINE_ALLOWS, RUST_NO_INLINE_TESTS,
};
use crate::{codebase, config, test_support};
use codebase::rules::{
    run_filesystem_rules, run_filesystem_rules_with_config, run_filesystem_rules_with_files,
    source_store_for_files, RuleFinding,
};
use codebase::ts_source::SourceStore;
use config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn scan_file_with_deferred_suppression(
    root: &Path,
    path: &Path,
    work: &RustWork,
    sources: &SourceStore,
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    scan::scan_file_outputs(
        root,
        path,
        work,
        sources,
        defer_suppression,
        syn::parse_file,
    )
    .into_iter()
    .map(|(_, finding)| finding)
    .collect()
}

fn scan_file_with_source_and_deferred_suppression(
    root: &Path,
    path: &Path,
    work: &RustWork,
    content: &str,
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    scan::scan_outputs_with_parser(
        root,
        path,
        work,
        content,
        None,
        defer_suppression,
        syn::parse_file,
    )
    .into_iter()
    .map(|(_, finding)| finding)
    .collect()
}

fn scan_test_file(root: &Path, path: &Path, work: &RustWork) -> Vec<RuleFinding> {
    let sources = source_store_for_files(&[path.to_path_buf()]);
    scan_file_with_deferred_suppression(root, path, work, &sources, false)
}

fn config_with_rule(rule: &str) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: rule.to_string(),
            scope: Some(RuleScope::Repository),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn max_lines_work_uses_default_test_limit_for_test_files() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let test_file = root.join("tests/large.rs");
    let config = config_with_rule(RUST_MAX_LINES_PER_FILE);
    let mut work = BTreeMap::new();

    add_max_lines_work(&root, &config, std::slice::from_ref(&test_file), &mut work).unwrap();

    assert_eq!(
        work.get(&test_file).unwrap().max_limits,
        vec![DEFAULT_TEST_MAX]
    );
}

#[test]
fn scan_file_reports_each_requested_rule_for_unreadable_file() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let missing = root.join("tests/does-not-exist.rs");
    let work = RustWork {
        max_limits: vec![1],
        inline_tests: true,
        inline_allows: true,
        ..Default::default()
    };

    let sources = source_store_for_files(std::slice::from_ref(&missing));
    let findings = scan_file_with_deferred_suppression(&root, &missing, &work, &sources, false);
    assert_eq!(findings.len(), 3);
    assert!(findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
}

#[test]
fn marker_positive_invalid_rust_reports_each_requested_ast_check() {
    let root = codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/filesystem-dispatch/rust-combined/fixture"),
    );
    let path = root.join("src/invalid.rs");
    let work = RustWork {
        max_limits: Vec::new(),
        inline_tests: true,
        inline_allows: true,
        ..Default::default()
    };

    let findings = scan_test_file(&root, &path, &work);
    assert_eq!(findings.len(), 2);
    assert!(findings
        .iter()
        .all(|finding| finding.target.as_deref() == Some("unanalyzable")));
}

#[test]
fn combined_scan_applies_line_suppression_before_releasing_source() {
    let root = PathBuf::from("/repo");
    let path = root.join("src/lib.rs");
    let work = RustWork {
        inline_allows: true,
        ..Default::default()
    };
    let source = "// no-mistakes-disable-next-line rust-no-inline-allows\n#[allow(dead_code)]\nfn hidden() {}\n";

    assert!(
        scan_file_with_source_and_deferred_suppression(&root, &path, &work, source, false)
            .is_empty()
    );
}

#[test]
fn combined_sources_are_memoized_for_all_rust_rules() {
    let root = codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/filesystem-dispatch/rust-combined/fixture"),
    );
    let config = config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let path = root.join("src/lib.rs");
    let files = vec![path];

    let exclusive_sources = source_store_for_files(&files);
    let exclusive =
        diagnostics_with_files_and_sources(&root, &config, &files, &exclusive_sources, false)
            .unwrap()
            .findings;
    assert_eq!(exclusive_sources.physical_read_count(), 1);

    let overlapping_sources = source_store_for_files(&files);
    let overlapping =
        diagnostics_with_files_and_sources(&root, &config, &files, &overlapping_sources, false)
            .unwrap()
            .findings;
    assert_eq!(overlapping_sources.physical_read_count(), 1);
    assert_eq!(exclusive, overlapping);
}

#[test]
fn matching_files_cover_roots_excludes_inline_work_and_invalid_options() {
    let root = codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/filesystem-dispatch/rust-combined/fixture"),
    );
    let lib = root.join("src/lib.rs");
    let invalid = root.join("src/invalid.rs");

    let mut allows = NoMistakesConfig::default();
    allows.rules.push(RuleDef {
        rule: RUST_NO_INLINE_ALLOWS.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("{roots: [\"src\"], excludes: [\"invalid\"]}").unwrap(),
        ..Default::default()
    });
    let mut work = BTreeMap::new();
    add_inline_allows_work(&root, &allows, &[lib.clone(), invalid.clone()], &mut work).unwrap();
    assert!(work.get(&lib).is_some_and(|entry| entry.inline_allows));
    assert!(!work.contains_key(&invalid));

    let mut tests = NoMistakesConfig::default();
    tests.rules.push(RuleDef {
        rule: RUST_NO_INLINE_TESTS.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(&format!("{{roots: [\"{}\"]}}", root.join("src").display()))
            .unwrap(),
        ..Default::default()
    });
    work.clear();
    add_inline_tests_work(&root, &tests, std::slice::from_ref(&lib), &mut work).unwrap();
    assert!(work.get(&lib).is_some_and(|entry| entry.inline_tests));

    let mut max_lines = config_with_rule(RUST_MAX_LINES_PER_FILE);
    max_lines.rules[0].options = serde_yaml::from_str("{srcMax: 50}").unwrap();
    work.clear();
    add_max_lines_work(&root, &max_lines, std::slice::from_ref(&lib), &mut work).unwrap();
    add_max_lines_work(&root, &max_lines, std::slice::from_ref(&lib), &mut work).unwrap();
    assert_eq!(work.get(&lib).unwrap().max_limits, vec![50]);

    assert!(is_excluded(
        Path::new("/repo"),
        Path::new("/elsewhere/generated.rs"),
        &["generated".to_string()]
    ));

    let mut invalid_opts = config_with_rule(RUST_MAX_LINES_PER_FILE);
    invalid_opts.rules[0].options = serde_yaml::from_str("true").unwrap();
    work.clear();
    assert!(add_max_lines_work(&root, &invalid_opts, &[lib], &mut work).is_err());
}

#[test]
fn combined_rust_parse_failure_honors_file_suppression() {
    let root = test_support::rule_fixture_root("file-input-analysis");
    let path = root.join("rust-allows/suppressed-malformed.rs");
    let work = RustWork {
        inline_allows: true,
        ..Default::default()
    };
    assert!(scan_test_file(&root, &path, &work).is_empty());
}

#[test]
fn is_excluded_matches_nested_portable_and_host_separator_excludes() {
    let root = Path::new("/repo");
    let file = root.join("src").join("generated").join("client.rs");
    assert!(is_excluded(root, &file, &["src/generated/".to_string()]));
    let native = format!(
        "src{}generated{}",
        std::path::MAIN_SEPARATOR,
        std::path::MAIN_SEPARATOR
    );
    assert!(is_excluded(root, &file, &[native]));
    assert!(!is_excluded(root, &file, &["src/other/".to_string()]));
}

#[test]
fn standalone_filesystem_rules_share_one_discovered_file_list() {
    let root = codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/check-runner/facts-and-filesystem/fixture"),
    );
    let config = root.join(".no-mistakes.yml");
    let files = codebase::ts_source::walk_files(&root, &[]);
    let expected = run_filesystem_rules_with_files(&root, Some(&config), &files).unwrap();
    let findings = run_filesystem_rules(&root, Some(&config)).unwrap();
    let rules: Vec<&str> = findings
        .iter()
        .map(|finding| finding.rule.as_str())
        .collect();
    assert_eq!(
        rules,
        vec![RUST_MAX_LINES_PER_FILE, RUST_NO_INLINE_TESTS],
        "expected both enabled filesystem rules to run with deterministic output: {findings:#?}"
    );
    assert_eq!(
        findings, expected,
        "standalone dispatch should match one shared pre-discovered file list"
    );
}

#[test]
fn standalone_filesystem_rules_preserve_project_roots_under_skipped_dirs() {
    let root = codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/filesystem-dispatch/project-under-skipped-dir/fixture"),
    );
    let config = root.join(".no-mistakes.yml");

    let findings = run_filesystem_rules(&root, Some(&config)).unwrap();

    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].rule, RUST_NO_INLINE_TESTS);
    assert_eq!(findings[0].file, "fixtures/app/src/lib.rs");
}

#[test]
fn combined_rust_rules_emit_all_configured_findings() {
    let root = codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/filesystem-dispatch/rust-combined/fixture"),
    );
    let config = root.join(".no-mistakes.yml");

    let findings = run_filesystem_rules(&root, Some(&config)).unwrap();
    let rules: Vec<&str> = findings
        .iter()
        .map(|finding| finding.rule.as_str())
        .collect();

    assert_eq!(
        rules,
        vec![
            RUST_MAX_LINES_PER_FILE,
            RUST_NO_INLINE_ALLOWS,
            RUST_NO_INLINE_TESTS,
        ],
        "{findings:#?}"
    );
    assert!(findings.iter().all(|finding| finding.file == "src/lib.rs"));
}

#[test]
fn supplied_config_rejects_malformed_discovery_roots_before_source_analysis() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check-runner/empty");
    let config: NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: rust-max-lines-per-file\n    scope: repository\n    options:\n      roots: 42\n",
    )
    .unwrap();
    let error = run_filesystem_rules_with_config(&root, &config, &[root.join(".no-mistakes.yml")])
        .unwrap_err();
    assert!(
        error.to_string().contains("rust-max-lines-per-file"),
        "{error:#}"
    );
    assert!(error.to_string().contains("sequence"), "{error:#}");
}

#[test]
fn run_filesystem_rules_execute_enabled_rust_rules() {
    for (fixture_path, rule) in [
        (
            "../../test-cases/codebase-analysis/filesystem-rules/fixture/rust-max-lines-per-file",
            RUST_MAX_LINES_PER_FILE,
        ),
        (
            "../../test-cases/codebase-analysis/filesystem-rules/fixture/rust-no-inline-tests",
            RUST_NO_INLINE_TESTS,
        ),
        (
            "../../test-cases/rules/rust-no-inline-allows/fixture/fail",
            RUST_NO_INLINE_ALLOWS,
        ),
    ] {
        let root = codebase::ts_resolver::normalize_path(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(fixture_path),
        );
        let findings = run_filesystem_rules(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
        assert!(findings.iter().any(|finding| finding.rule == rule));
    }
}

#[test]
fn run_filesystem_rules_with_files_executes_all_enabled_rust_rules() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/facts-and-filesystem/fixture");
    let findings = run_filesystem_rules_with_files(
        &root,
        Some(&root.join(".no-mistakes.yml")),
        &[root.join("src/lib.rs")],
    )
    .unwrap();
    assert!(findings.iter().any(|f| f.rule == RUST_MAX_LINES_PER_FILE));
    assert!(findings.iter().any(|f| f.rule == RUST_NO_INLINE_TESTS));
}

#[test]
fn prepared_fragment_loading_uses_the_shared_snapshot_source_store() {
    let root = codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/config-fragments/valid"),
    );
    let snapshot = codebase::ts_source::VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    codebase::rules::run_filesystem_rules_with_visible_and_snapshot(&root, None, &[], &snapshot)
        .unwrap();
    assert_eq!(sources.physical_read_count(), 3);
}

#[test]
fn aggregate_reads_rust_sources_once_without_global_suppression_rereads() {
    let root = codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/filesystem-dispatch/rust-combined/fixture"),
    );
    let config_path = root.join(".no-mistakes.yml");
    let config = config::v2::load_v2_config(&root, Some(&config_path)).unwrap();
    let snapshot = codebase::ts_source::VisiblePathSnapshot::new(&root);
    let files = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    sources.read_path(&root.join("src/lib.rs")).unwrap();
    assert_eq!(sources.physical_read_count(), 1);

    let findings = codebase::rules::run_filesystem_rules_with_config_snapshot_catalog_and_sources(
        &root,
        &config,
        &files,
        codebase::rules::filesystem_dispatch::PreparedFilesystemRuleInputs {
            dependency_graph: None,
            session: None,
            snapshot: &snapshot,
            next_config_resolver: None,
            vitest_catalog: None,
            sources: std::sync::Arc::clone(&sources),
            workflow_documents: None,
            tsconfig_gate_project_inputs: None,
            config_path: None,
        },
    )
    .unwrap();

    assert_eq!(findings.len(), 3, "{findings:#?}");
    assert_eq!(sources.physical_read_count(), 1);
}

#[test]
fn redirect_task_propagates_rule_and_other_filesystem_errors() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/nextjs-redirect-destinations/fixture/low-path-alias")
        .canonicalize()
        .unwrap();
    let files = codebase::ts_source::walk_files(&root, &[]);
    let snapshot = codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &files);
    let sources = snapshot.source_store_for(&root);
    let catalog = codebase::ts_resolver::TsConfigCatalog::from_visible_and_sources(
        &root,
        std::slice::from_ref(&root),
        &files,
        &sources,
    );
    let session = codebase::analysis_session::AnalysisSession::disabled();
    let resolver = codebase::rules::nextjs_redirect_destinations::PreparedConfigResolver::new(
        &catalog, &files, &session,
    );
    for prepared_resolver in [None, Some(&resolver)] {
        for deferred in [false, true] {
            for (rule, options) in [
                (
                    codebase::rules::NEXTJS_REDIRECT_DESTINATIONS,
                    "{ configPath: false }",
                ),
                (RUST_MAX_LINES_PER_FILE, "{ srcMax: wrong-type }"),
            ] {
                let mut config = config::v2::NoMistakesConfig::default();
                config.rules.push(config::v2::schema::RuleDef {
                    rule: rule.into(),
                    scope: Some(config::v2::schema::RuleScope::Repository),
                    options: serde_yaml::from_str(options).unwrap(),
                    ..Default::default()
                });
                let result = no_mistakes_core::check_tasks::run_filesystem_rules_check_with_facts(
                    &root,
                    &config,
                    true,
                    &files,
                    codebase::rules::filesystem_dispatch::PreparedFilesystemRuleInputs {
                        dependency_graph: None,
                        session: None,
                        snapshot: &snapshot,
                        next_config_resolver: prepared_resolver,
                        vitest_catalog: None,
                        sources: std::sync::Arc::clone(&sources),
                        workflow_documents: None,
                        tsconfig_gate_project_inputs: None,
                        config_path: None,
                    },
                    None,
                    deferred,
                );
                let error = result
                    .err()
                    .expect("invalid options must propagate through the task");
                assert!(error.to_string().contains(rule), "{error:#}");
            }
        }
    }
}
