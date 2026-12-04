use super::super::{BaselineCoverage, BaselineEntry};
use crate::codebase::check_facts::CheckFactPlan;
use crate::config::v2::NoMistakesConfig;
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn loaded_baseline_marks_only_observed_advisories_stale() {
    use super::super::BaselineRun;
    use crate::codebase::analysis_session::AnalysisSession;
    use crate::codebase::rules::disable_directive_audit::PreparedDisableDirectives;
    use crate::codebase::ts_source::VisiblePathSnapshot;

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-baseline/current")
        .canonicalize()
        .unwrap();
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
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
        false,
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
