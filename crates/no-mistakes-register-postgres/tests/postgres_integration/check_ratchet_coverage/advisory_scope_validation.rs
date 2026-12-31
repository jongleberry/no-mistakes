use no_mistakes_core::check_ratchet::{BaselineCoverage, BaselineEntry, BaselineRun};
use no_mistakes_core::codebase::check_facts::CheckFactPlan;
use no_mistakes_core::codebase::ts_source::VisiblePathSnapshot;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::check_ratchet::Coverage;
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn loaded_baseline_marks_only_observed_advisories_stale() {
    use no_mistakes_core::codebase::analysis_session::AnalysisSession;
    use no_mistakes_core::codebase::rules::disable_directive_audit::PreparedDisableDirectives;

    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../test-cases/check-baseline/current",
    )
    .canonicalize()
    .unwrap();
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let visible = VisiblePathSnapshot::new(&root);
    let files = visible.paths_for(&root);
    let sources = visible.source_store_for(&root);
    let session = AnalysisSession::new(None);
    let directives = PreparedDisableDirectives::prepare_with_session(
        &root,
        &config,
        &files,
        &files,
        &sources,
        Some(&session),
    )
    .unwrap();
    let run = BaselineRun::load(
        &root,
        &sources,
        &visible,
        config.baseline_ratchet.as_deref(),
        no_mistakes_core::check_ratchet::BaselineWriteMode::ReadOnly,
    )
    .unwrap()
    .unwrap();
    let coverage = run
        .coverage(
            &config,
            &CheckFactPlan::default(),
            &files,
            &session,
            &directives,
        )
        .unwrap();
    let report = run.finish(Vec::new(), coverage).unwrap();
    assert!(!report.baseline_updated);
    assert!(!report.stale.is_empty());
    assert!(report
        .stale
        .iter()
        .all(|entry| entry.kind == "advisory:no-empty-or-comments-only-files"));
}

#[test]
fn rejects_invalid_advisory_scope_configuration() {
    let root = Path::new("/repo");
    for (rule, expected) in [
        (
            "rule: no-empty-or-comments-only-files\nscope: repository\noptions: {extensions: true}",
            "extensions",
        ),
        (
            "rule: postgres-table-shape\nscope: repository\noptions: {schemaCatalogPath: ../outside.json}",
            "schemaCatalogPath",
        ),
        (
            "rule: postgres-redundant-index\nscope: repository\noptions: {useSchemaCatalog: invalid}",
            "useSchemaCatalog",
        ),
    ] {
        let config = NoMistakesConfig {
            rules: vec![serde_yaml::from_str(rule).unwrap()],
            ..Default::default()
        };
        let Err(error) = BaselineCoverage::planned(root, &config, &CheckFactPlan::default()) else {
            panic!("invalid {expected} was accepted");
        };
        assert!(format!("{error:#}").contains(expected), "{error:#}");
    }
}

#[test]
fn unplanned_catalogs_do_not_mark_baseline_entries_stale() {
    let root = Path::new("/repo");
    let config = NoMistakesConfig {
        rules: vec![
            serde_yaml::from_str("rule: postgres-table-shape\nscope: repository\n").unwrap(),
            serde_yaml::from_str(
                "rule: postgres-table-shape\nscope: repository\noptions: {schemaCatalogPath: schema.json}",
            )
            .unwrap(),
        ],
        ..Default::default()
    };
    let coverage = BaselineCoverage::planned(root, &config, &CheckFactPlan::default()).unwrap();
    assert!(!coverage.checked(&BaselineEntry {
        kind: "advisory:postgres-table-shape".into(),
        file: "schema.json".into(),
        fingerprint: "a".repeat(32),
        count: 1,
        analysis_profiles: BTreeSet::new(),
    }));
}

#[test]
fn refuses_to_publish_a_baseline_from_incomplete_coverage() {
    let source = no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../test-cases/check-baseline/current",
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path();
    let config = no_mistakes_core::config::v2::load_v2_config(root, None).unwrap();
    let visible = VisiblePathSnapshot::new(root);
    let run = BaselineRun::load(
        root,
        &visible.source_store_for(root),
        &visible,
        config.baseline_ratchet.as_deref(),
        no_mistakes_core::check_ratchet::BaselineWriteMode::Write,
    )
    .unwrap()
    .unwrap();
    let error = run
        .finish(Vec::new(), BaselineCoverage::Incomplete)
        .unwrap_err();
    assert!(error.to_string().contains("and a complete report"));
}

#[test]
fn generic_advisory_coverage_respects_enabled_rule_paths() {
    let root = Path::new("/repo");
    let config: NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: agents-md-max-size\n    scope: repository\n    include: ['docs/**']\n",
    )
    .unwrap();
    let coverage = BaselineCoverage::planned(root, &config, &CheckFactPlan::default()).unwrap();

    for (kind, file, checked) in [
        ("advisory:agents-md-max-size", "docs/AGENTS.md", true),
        ("advisory:agents-md-max-size", "src/AGENTS.md", false),
        ("advisory:readme-max-size", "docs/README.md", false),
    ] {
        assert_eq!(
            coverage.checked(&BaselineEntry {
                kind: kind.into(),
                file: file.into(),
                fingerprint: "a".repeat(32),
                count: 1,
                analysis_profiles: BTreeSet::new(),
            }),
            checked,
            "{kind}: {file}"
        );
    }
}

#[test]
fn incomplete_coverage_preserves_all_unchecked_profiles() {
    let profiles = BTreeSet::from(["profile-a".to_owned(), "profile-b".to_owned()]);
    let mut entry = BaselineEntry {
        kind: "unproven-query".into(),
        file: "src/query.ts".into(),
        fingerprint: "a".repeat(32),
        count: 1,
        analysis_profiles: profiles.clone(),
    };
    assert!(BaselineCoverage::Incomplete.retain_unchecked_entry(&mut entry));
    assert_eq!(entry.analysis_profiles, profiles);
}
