use super::*;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};

fn fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/rules/tsconfig-gate-coverage")
            .join(name),
    )
}

fn config(root: &Path) -> NoMistakesConfig {
    crate::config::v2::load_v2_config(root, Some(&root.join(".no-mistakes.yml"))).unwrap()
}

fn check(root: &Path, config: &NoMistakesConfig) -> anyhow::Result<Vec<RuleFinding>> {
    let paths = crate::codebase::ts_source::discover_files(root, &[]);
    let workflows = crate::test_support::registered::workflows(root, &config.ci);
    let sources = crate::codebase::rules::source_store_for_files(&paths);
    let workspace =
        crate::codebase::package_analysis::load_indexed_from_source_store(root, &sources)?;
    let project_source_inputs = prepare_project_source_inputs(root, &paths, &sources, &workspace);
    check_with_prepared(
        root,
        config,
        PreparedInputs {
            tracked_paths: &paths,
            workflows: &workflows,
            project_source_inputs: &project_source_inputs,
            sources: &sources,
            config_path: Some(&root.join(".no-mistakes.yml")),
        },
    )
}

#[test]
fn unread_tsconfigs_defer_to_tsc_without_rereading_prepared_sources() {
    let source = fixture_root("no-check");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = crate::codebase::ts_resolver::normalize_path(fixture.path());
    let config = config(&root);
    let paths = crate::codebase::ts_source::discover_files(&root, &[]);
    let workflows = crate::test_support::registered::workflows(&root, &config.ci);
    let sources = crate::codebase::rules::source_store_for_files(&paths);
    let workspace =
        crate::codebase::package_analysis::load_indexed_from_source_store(&root, &sources).unwrap();
    let project_source_inputs = prepare_project_source_inputs(&root, &paths, &sources, &workspace);
    std::fs::remove_file(root.join("override/tsconfig.json")).unwrap();

    let prepared = PreparedInputs {
        tracked_paths: &paths,
        workflows: &workflows,
        project_source_inputs: &project_source_inputs,
        sources: &sources,
        config_path: Some(&root.join(".no-mistakes.yml")),
    };
    let report = check_with_prepared(&root, &config, prepared).unwrap();
    assert!(report
        .iter()
        .all(|finding| finding.file != "override/tsconfig.json"));
    let reads_after_first_check = sources.physical_read_count();

    let report = check_with_prepared(
        &root,
        &config,
        PreparedInputs {
            tracked_paths: &paths,
            workflows: &workflows,
            project_source_inputs: &project_source_inputs,
            sources: &sources,
            config_path: Some(&root.join(".no-mistakes.yml")),
        },
    )
    .unwrap();
    assert!(report
        .iter()
        .all(|finding| finding.file != "override/tsconfig.json"));
    assert_eq!(sources.physical_read_count(), reads_after_first_check);
}

// Saved-fixture finding cases moved to cli_pkgcfg_snapshot_tsconfig_gate_coverage;
// unit tests moved to crates/no-mistakes-rules-tsconfig-gate. Invalid filters and
// read counts stay here because check JSON does not show those results.

#[test]
fn invalid_rule_filter_is_returned_without_partial_coverage_findings() {
    let root = fixture_root("missing-ci");
    let mut config = config(&root);
    config.rules = vec![RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        include: vec!["[".to_string()],
        ..Default::default()
    }];
    assert!(check(&root, &config).is_err());
}
