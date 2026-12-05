use super::*;
use crate::test_support::{git_commit_all, git_init, materialize_saved_fixture};

#[test]
fn standalone_crap_keeps_valid_records_and_routes_source_diagnostics() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture =
        materialize_saved_fixture(&repository.join("test-cases/rules/crap/fixture/coverage-paths"));
    let root = fixture.path();
    std::fs::copy(
        repository.join("fixtures/coverage/invalid_utf8.lcov"),
        root.join("invalid-utf8.lcov"),
    )
    .unwrap();
    let files = ["src/before.ts", "src/opaque.rs"].map(|file| root.join(file));
    let default = crate::config::v2::load_v2_config(root, None).unwrap();
    let default_findings = check_with_files(root, &default, &files).unwrap();
    let findings = &default_findings;
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0].target.as_deref(), Some("before"));
    assert_eq!(findings[1].target.as_deref(), Some("unanalyzable"));
    assert!(findings[0].message.contains("100.0% line coverage"));
    assert!(findings[1].message.contains("could not analyze Rust macro"));

    let custom = crate::config::v2::load_v2_config(root, Some(&root.join("custom.yml"))).unwrap();
    let findings = check_with_files(root, &custom, &files).unwrap();
    assert_eq!(findings.len(), 3);
    assert!(findings.iter().any(|finding| {
        finding.target.as_deref() == Some("stale-baseline")
            && finding.file == "src/before.ts"
            && finding
                .message
                .starts_with("Review this source.: stale baseline entry for `removed`")
    }));
    assert!(findings
        .iter()
        .all(|finding| finding.message.starts_with("Review this source.")));
    assert!(findings.iter().any(|finding| {
        finding.target.as_deref() == Some("unanalyzable")
            && finding.message.contains("line 2, column 5")
    }));
    insta::assert_snapshot!(
        "coverage_and_source_diagnostic_routes",
        serde_json::to_string_pretty(&[default_findings, findings]).unwrap()
    );
}

#[test]
fn standalone_crap_enforces_saved_complexity_ceilings_and_reports_a_bad_file() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture =
        materialize_saved_fixture(&repository.join("test-cases/rules/crap/fixture/coverage-paths"));
    let root = fixture.path();
    let paths = [root.join("src/before.ts")];
    let ceilings =
        crate::config::v2::load_v2_config(root, Some(&root.join("ceilings.yml"))).unwrap();
    let findings = check_with_files(root, &ceilings, &paths).unwrap();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert!(findings[0]
        .message
        .contains("complexity 2, above its saved complexity ceiling 1"));
    let bad =
        crate::config::v2::load_v2_config(root, Some(&root.join("bad-ceilings.yml"))).unwrap();
    let findings = check_with_files(root, &bad, &paths).unwrap();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].file, "broken.json");
    assert!(findings[0]
        .message
        .starts_with("could not use CRAP complexity ceilings"));
}

#[test]
fn standalone_crap_reports_bad_baseline_and_propagates_diff_setup_errors() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture =
        materialize_saved_fixture(&repository.join("test-cases/rules/crap/fixture/coverage-paths"));
    let root = fixture.path();
    git_init(root);
    git_commit_all(root, "base");
    let paths = [root.join("src/before.ts")];
    let baseline =
        crate::config::v2::load_v2_config(root, Some(&root.join("bad-baseline.yml"))).unwrap();
    let findings = check_with_files(root, &baseline, &paths).unwrap();
    assert_eq!(findings.len(), 2, "{findings:#?}");
    assert!(findings.iter().any(|finding| {
        finding.file == "broken.json"
            && finding.target.as_deref() == Some("invalid-baseline")
            && finding.message.contains("invalid baseline contents")
    }));
    assert!(findings.iter().any(|finding| {
        finding.file == "src/before.ts"
            && finding.target.as_deref() == Some("before")
            && finding.message.contains("CRAP score 2.00")
    }));

    let diff = crate::config::v2::load_v2_config(root, Some(&root.join("diff.yml"))).unwrap();
    let error = check_with_files(root, &diff, &paths).unwrap_err();
    assert!(
        error
            .chain()
            .any(|cause| cause.to_string() == "resolve CRAP diff base"),
        "{error:#}"
    );
}

#[test]
fn rejects_bad_crap_options_and_globs_before_and_during_evaluation() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let source = std::fs::read_to_string(
        repo.join("fixtures/metrics/crap/options/malformed-applications.yml"),
    )
    .unwrap();
    let configs: Vec<NoMistakesConfig> = serde_yaml::from_str(&source).unwrap();
    assert_eq!(configs.len(), 3);
    let files = [repo.join("test-cases/rules/crap/fixture/coverage-paths/src/before.ts")];
    let sources = super::super::source_store_for_files(&files);
    for (config, expected) in configs.iter().zip(["max", "max", "glob"]) {
        let error = add_demands(&repo, config, &files, None, &mut BTreeMap::new()).unwrap_err();
        assert!(format!("{error:#}").contains(expected), "{error:#}");
        let rule = config
            .rule_applications(RULE_ID)
            .into_iter()
            .next()
            .unwrap();
        let error = run_application(&repo, config, &files, None, &sources, None, rule)
            .err()
            .unwrap();
        assert!(format!("{error:#}").contains(expected), "{error:#}");
    }
}

#[test]
fn file_scope_limits_complexity_demands_to_selected_files() {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/crap/fixture/scoped-demands"),
    );
    let selected = root.join("src/selected.ts");
    let unselected = root.join("src/unselected.ts");
    let files = [selected.clone(), unselected.clone()];
    let config =
        crate::config::v2::load_v2_config(&root, Some(&root.join("file-scope.yml"))).unwrap();

    let demanded =
        super::super::complexity::required_files(&root, &config, &files, None).unwrap();
    assert_eq!(
        demanded.keys().cloned().collect::<Vec<_>>(),
        vec![selected.clone()]
    );
    assert!(!demanded.contains_key(&unselected));

    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &files);
    let findings = crate::codebase::rules::run_filesystem_rules_with_config_and_snapshot(
        &root, &config, &files, &snapshot,
    )
    .unwrap();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].file, "src/selected.ts");
    assert_eq!(findings[0].target.as_deref(), Some("selected"));
}

#[test]
fn diff_scope_limits_demands_reuses_session_diff_and_defers_bad_base() {
    use crate::codebase::check_facts::{
        collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
    };
    use crate::diagnostics::{InvocationGuard, InvocationObserver};
    use std::sync::Arc;

    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let fixture =
        materialize_saved_fixture(&repository.join("test-cases/rules/crap/fixture/scoped-demands"));
    let root = normalize_path(fixture.path());
    git_init(&root);
    git_commit_all(&root, "base");

    let selected = root.join("src/selected.ts");
    let unselected = root.join("src/unselected.ts");
    let files = [selected.clone(), unselected.clone()];
    std::fs::copy(
        repository.join("fixtures/metrics/crap/diff/selected-changed.ts"),
        &selected,
    )
    .unwrap();

    let diff_config =
        crate::config::v2::load_v2_config(&root, Some(&root.join("diff-scope.yml"))).unwrap();
    let observer = InvocationObserver::new(true);
    let session = AnalysisSession::new(Some(Arc::clone(&observer)));
    let sources = super::super::source_store_for_files(&files);
    let output = {
        let _guard = InvocationGuard::install(Arc::clone(&observer));
        let complexity_paths =
            super::super::complexity::required_files(&root, &diff_config, &files, Some(&session))
                .unwrap();
        assert_eq!(
            complexity_paths.keys().cloned().collect::<Vec<_>>(),
            vec![selected.clone()]
        );
        assert!(!complexity_paths.contains_key(&unselected));
        let facts = collect_check_facts_with_graph_files_playwright_and_sources(
            &root,
            complexity_paths.keys().cloned().collect(),
            Vec::new(),
            CheckFactPlan {
                complexity_paths,
                ..Default::default()
            },
            None,
            Arc::clone(&sources),
        );
        assert_eq!(facts.ts.len(), 1);
        assert!(facts.ts.contains_key(&selected));
        diagnostics_prepared(
            &root,
            &diff_config,
            &files,
            Some(&facts),
            &sources,
            Some(&session),
            false,
        )
        .unwrap()
    };
    assert_eq!(output.findings.len(), 1, "{:#?}", output.findings);
    assert_eq!(output.findings[0].target.as_deref(), Some("selected"));
    let work = observer.snapshot().work;
    assert_eq!(work.get("changed_lines.computations").copied(), Some(1));
    assert_eq!(work.get("changed_lines.cache_hits").copied(), Some(1));

    let missing_base =
        crate::config::v2::load_v2_config(&root, Some(&root.join("missing-base.yml"))).unwrap();
    let partial = AnalysisSession::new(None);
    partial.enable_partial_checks();
    let demanded =
        super::super::complexity::required_files(&root, &missing_base, &files, Some(&partial))
            .unwrap();
    assert!(demanded.is_empty());
    let output = diagnostics_prepared(
        &root,
        &missing_base,
        &files,
        None,
        &sources,
        Some(&partial),
        false,
    )
    .unwrap();
    assert!(output.findings.is_empty());
    let failures = partial.check_failures();
    assert_eq!(failures.len(), 1, "{failures:#?}");
    assert_eq!(failures[0].consumer, RULE_ID);
    assert!(failures[0].message.contains("resolve CRAP diff base"));

    // Rust-only inputs skip TS complexity demand preparation without spawning Git.
    let rust_only_root = normalize_path(
        &repository.join("test-cases/rules/crap/fixture/coverage-paths"),
    );
    let rust_config = crate::config::v2::load_v2_config(
        &rust_only_root,
        Some(&rust_only_root.join("opaque-diff.yml")),
    )
    .unwrap();
    let rust_demands = super::super::complexity::required_files(
        &rust_only_root,
        &rust_config,
        &[rust_only_root.join("src/opaque.rs")],
        None,
    )
    .unwrap();
    assert!(rust_demands.is_empty());
}
