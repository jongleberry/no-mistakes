use super::super::{profile_id, BaselineCoverage, BaselineEntry};
use crate::codebase::check_facts::CheckFactPlan;
use crate::codebase::postgres_analysis::identifier_plan::SqlIdentifierScan;
use crate::codebase::postgres_analysis::options::EmbeddedSqlOptions;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn coverage_checks_incomplete_low_profiles_and_generic_kinds() {
    let root = Path::new("/repo");
    let rule: RuleDef =
        serde_yaml::from_str("rule: postgres-no-offset\nscope: repository\n").unwrap();
    let config = NoMistakesConfig {
        rules: vec![rule],
        ..Default::default()
    };
    let profile = EmbeddedSqlOptions {
        import_specifier: "@example/db".to_string(),
        executor_names: vec!["execute".to_string()],
        ..Default::default()
    };
    let mut plan = CheckFactPlan::default();
    plan.sql_identifier_profiles.insert(
        profile.clone(),
        vec![SqlIdentifierScan::new(
            root,
            &config,
            &config.rules[0],
            0,
            &["src/*.ts".to_string()],
            &[],
        )
        .unwrap()],
    );
    let coverage = BaselineCoverage::planned(root, &config, &plan).unwrap();

    let low_entry = BaselineEntry {
        kind: "unproven-query".to_string(),
        file: "src/client.ts".to_string(),
        fingerprint: "0".repeat(32),
        count: 1,
        analysis_profiles: BTreeSet::from([profile_id(&profile, true)]),
    };
    assert!(!BaselineCoverage::Incomplete.checked(&low_entry));
    assert!(coverage.checked(&low_entry));

    let covered_advisory = BaselineEntry {
        kind: "advisory:postgres-no-offset".into(),
        analysis_profiles: BTreeSet::new(),
        ..low_entry.clone()
    };
    assert!(coverage.checked(&covered_advisory));
    assert!(!coverage.checked(&BaselineEntry {
        kind: "advisory:postgres-explicit-columns".into(),
        ..covered_advisory
    }));

    let mut invalid_config = config.clone();
    invalid_config.rules[0].exclude = vec!["[".into()];
    assert!(BaselineCoverage::planned(root, &invalid_config, &plan).is_err());

    let unprofiled = BaselineEntry {
        analysis_profiles: BTreeSet::new(),
        ..low_entry.clone()
    };
    assert!(coverage.checked(&unprofiled));

    let custom_kind = BaselineEntry {
        kind: "custom".to_string(),
        analysis_profiles: BTreeSet::new(),
        ..low_entry
    };
    assert!(coverage.checked(&custom_kind));
}

#[test]
fn validate_document_rejects_every_malformed_entry_shape() {
    use super::super::{io::validate, BaselineDocument, VERSION};
    let valid_entry = BaselineEntry {
        kind: "unanalyzable".to_string(),
        file: "src/a.ts".to_string(),
        fingerprint: "a".repeat(32),
        count: 1,
        analysis_profiles: BTreeSet::new(),
    };
    let check_err = |version, entries| {
        assert!(validate(&BaselineDocument { version, entries }).is_err());
    };
    check_err(VERSION + 1, vec![valid_entry.clone()]);
    check_err(
        VERSION,
        vec![BaselineEntry {
            file: "../escape.ts".to_string(),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            file: "src//a.ts".to_string(),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            kind: "unknown-kind".to_string(),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            kind: "advisory:   ".to_string(),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            fingerprint: "A".repeat(32),
            ..valid_entry.clone()
        }],
    );
    check_err(
        VERSION,
        vec![BaselineEntry {
            count: 0,
            ..valid_entry.clone()
        }],
    );
    check_err(VERSION, vec![valid_entry.clone(), valid_entry]);
}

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
