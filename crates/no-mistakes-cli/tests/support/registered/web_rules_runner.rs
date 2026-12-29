use no_mistakes::check_runner::{run_all_with_evidence, CheckResults};
use no_mistakes::check_tasks::run_filesystem_rules_check_with_facts;
use no_mistakes::codebase::rules;
use no_mistakes::codebase::ts_source::{walk_files, VisiblePathSnapshot};
use no_mistakes::config::v2::schema::{RuleDef, RuleScope};
use no_mistakes::config::v2::NoMistakesConfig;
use std::path::PathBuf;

fn run_all(
    root: PathBuf,
    config_path: Option<PathBuf>,
    tsconfig_path: Option<PathBuf>,
) -> anyhow::Result<CheckResults> {
    run_all_with_evidence(root, config_path, tsconfig_path, false, false)
}

#[test]
fn redirect_task_keeps_standalone_preparation_suppression_and_disabled_paths() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/nextjs-redirect-destinations/fixture/low-path-alias")
        .canonicalize()
        .unwrap();
    let files = walk_files(&root, &[]);
    let snapshot = VisiblePathSnapshot::from_paths(&root, &files);
    let sources = snapshot.source_store_for(&root);
    let mut configured = NoMistakesConfig::default();
    configured.rules.push(RuleDef {
        rule: rules::NEXTJS_REDIRECT_DESTINATIONS.into(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("{ effort: low, unanalyzable: advise }").unwrap(),
        ..Default::default()
    });
    rules::analysis_policy::prepare_rule_analysis(&root, &mut configured, &files, &sources)
        .unwrap();
    for enabled in [false, true] {
        for has_rule in [false, true] {
            for deferred in [false, true] {
                let empty = NoMistakesConfig::default();
                let config = if has_rule { &configured } else { &empty };
                let result = run_filesystem_rules_check_with_facts(
                    &root,
                    config,
                    enabled,
                    &files,
                    rules::filesystem_dispatch::PreparedFilesystemRuleInputs {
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
                    None,
                    deferred,
                )
                .unwrap();
                let expected = if enabled && has_rule { 2 } else { 0 };
                assert_eq!(result.findings.len(), expected);
                assert_eq!(result.advisories.len(), expected);
                assert!(result.warning.is_none());
            }
        }
    }
}

#[test]
fn aggregate_next_config_uses_the_importing_packages_path_alias() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/nextjs-config-path-alias");
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&source);
    let results = run_all(fixture.path().to_path_buf(), None, None).unwrap();
    assert_eq!(results.rules.len(), 1, "{:?}", results.rules);
    let finding = &results.rules[0];
    assert_eq!(finding.file, "packages/web/next-shared.ts");
    assert!(finding.message.contains("redirect destination '/gone'"));
}

#[test]
fn aggregate_next_config_admits_configured_project_tsconfig_without_a_workspace() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/nextjs-config-path-alias-project");
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&source);
    let results = run_all(fixture.path().to_path_buf(), None, None).unwrap();
    assert_eq!(results.rules.len(), 1, "{:?}", results.rules);
    assert_eq!(results.rules[0].file, "packages/web/next-shared.ts");
    assert!(results.rules[0]
        .message
        .contains("redirect destination '/gone'"));
}
