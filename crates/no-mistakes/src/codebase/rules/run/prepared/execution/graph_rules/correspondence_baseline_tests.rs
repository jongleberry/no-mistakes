use super::*;
use crate::codebase::check_outcome::{check_application_key, CheckFailure, Prerequisite};
use crate::codebase::ts_source::{FileInventory, SourceStore};
use std::path::PathBuf;
use std::sync::Arc;

fn baseline_root() -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/test-correspondence/baseline"),
    )
}

fn run_config(
    config: &crate::config::v2::NoMistakesConfig,
    skip_application: bool,
) -> Vec<RuleFinding> {
    let root = baseline_root();
    let plan = test_correspondence::graph_plan(config).unwrap();
    let tsconfig = crate::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let graph = DepGraph::build_with_plan(&root, &tsconfig, plan).unwrap();
    let files = vec![root.join("existing.test.ts"), root.join("new.spec.ts")];
    let mut inventory = files.clone();
    inventory.extend(
        [
            "compact.json",
            "existing.json",
            "stale.json",
            "disjoint.json",
            "ignored.json",
        ]
        .map(|name| root.join(name)),
    );
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&inventory)));
    let shared = crate::codebase::check_facts::CheckFactMap {
        files,
        ..Default::default()
    };
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    session.enable_partial_checks();
    session.set_check_prerequisite("codebase.canonical-graph", Prerequisite::Ready(()));
    if skip_application {
        session.set_check_prerequisite(
            &check_application_key(&config.rules[0], 1),
            Prerequisite::Failed(vec![CheckFailure {
                consumer: test_correspondence::RULE_ID.into(),
                file: None,
                property: None,
                message: "failed application".into(),
            }]),
        );
    }
    collect_stage(
        crate::codebase::rules::GraphStage::All,
        GraphRuleRequest {
            root: &root,
            config,
            config_path: None,
            shared: &shared,
            prepared_graph: None,
            dependency_graph: Some(&graph),
            inferred_roots: None,
            sources: Some(&sources),
            tsconfig_catalog: None,
            prepared_vitest_projects: None,
            prepared_playwright_projects: None,
        },
        Some(&session),
    )
    .unwrap()
    .findings
}

fn run(config_name: &str, skip_application: bool) -> Vec<(String, String)> {
    let root = baseline_root();
    let config = crate::config::v2::load_v2_config(&root, Some(&root.join(config_name))).unwrap();
    run_config(&config, skip_application)
        .into_iter()
        .map(|finding| (finding.rule, finding.file))
        .collect()
}

#[test]
fn partial_checks_share_baseline_rows_across_applications() {
    assert_eq!(
        run("overlapping.yml", false),
        [(
            "test-correspondence".to_owned(),
            "existing.test.ts".to_owned()
        )]
    );
}

#[test]
fn partial_checks_report_baseline_rows_once_after_every_application() {
    assert_eq!(
        run("stale.yml", false),
        [
            ("unused-allow-entry".to_owned(), "stale.json".to_owned()),
            ("unused-allow-entry".to_owned(), "stale.json".to_owned())
        ]
    );
}

#[test]
fn stale_row_stays_reported_when_another_application_checked_its_file() {
    assert_eq!(
        run("disjoint.yml", false),
        [("unused-allow-entry".to_owned(), "disjoint.json".to_owned())]
    );
}

#[test]
fn skipped_application_does_not_report_its_baseline_rows_as_unused() {
    assert!(run("stale.yml", true).is_empty());
}

#[test]
fn failed_application_does_not_report_unused_baseline_rows() {
    assert!(run("failed.yml", false).is_empty());
}

#[test]
fn baseline_row_for_an_existing_file_outside_the_rule_universe_stays_silent() {
    assert!(run("ignored.yml", false).is_empty());
}

#[test]
fn baseline_unused_allow_policies_attribute_per_application() {
    use crate::config::v2::DisableDirectivePolicy;

    let root = baseline_root();
    let config =
        crate::config::v2::load_v2_config(&root, Some(&root.join("policy-override.yml"))).unwrap();
    let findings = run_config(&config, false);
    let policies: Vec<_> = findings
        .iter()
        .map(|finding| {
            (
                finding.file.as_str(),
                config.unused_allow_policy_for(finding),
            )
        })
        .collect();
    assert_eq!(
        policies,
        [
            ("compact.json", DisableDirectivePolicy::Report),
            ("stale.json", DisableDirectivePolicy::Advise),
            ("stale.json", DisableDirectivePolicy::Advise),
        ]
    );
}

#[test]
fn shared_baseline_file_promotes_stricter_policy_and_skips_all_ignore() {
    use crate::config::v2::DisableDirectivePolicy;

    let root = baseline_root();
    for (first, second, expected) in [
        (
            DisableDirectivePolicy::Advise,
            DisableDirectivePolicy::Report,
            Some(DisableDirectivePolicy::Report),
        ),
        (
            DisableDirectivePolicy::Report,
            DisableDirectivePolicy::Advise,
            Some(DisableDirectivePolicy::Report),
        ),
        (
            DisableDirectivePolicy::Ignore,
            DisableDirectivePolicy::Advise,
            Some(DisableDirectivePolicy::Advise),
        ),
        (
            DisableDirectivePolicy::Ignore,
            DisableDirectivePolicy::Ignore,
            None,
        ),
    ] {
        let mut config =
            crate::config::v2::load_v2_config(&root, Some(&root.join("disjoint.yml"))).unwrap();
        config.rules[0].report_unused_allow_entries = Some(first);
        config.rules[1].report_unused_allow_entries = Some(second);
        let findings = run_config(&config, false);
        let actual = findings
            .first()
            .map(|finding| config.unused_allow_policy_for(finding));
        assert_eq!(actual, expected, "first={first:?} second={second:?}");
    }
}
