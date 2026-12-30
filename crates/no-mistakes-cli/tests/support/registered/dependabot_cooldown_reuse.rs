use crate::{codebase, config};
use codebase::rules::{dependabot_cooldown_policy, source_store_for_files};
use config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use no_mistakes_core::codebase::ci_workflows::WorkflowYamlSource;
use no_mistakes_register_quality::package_config::pnpm_release_age_policy;
use std::path::PathBuf;

#[test]
fn co_configured_pnpm_release_age_policy_reuses_the_dependabot_parse() {
    let root = codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/dependabot-cooldown-policy/fixture/merge-keys"),
    );
    let files = [
        ".github/dependabot.yml",
        "pnpm-workspace.yaml",
        "package.json",
    ]
    .map(|path| root.join(path));
    let sources = source_store_for_files(&files);
    let mut cfg = NoMistakesConfig {
        rules: vec![
            RuleDef {
                rule: dependabot_cooldown_policy::RULE_ID.into(),
                scope: Some(RuleScope::Repository),
                options: serde_yaml::from_str("minimumDays: 7").unwrap(),
                ..Default::default()
            },
            RuleDef {
                rule: pnpm_release_age_policy::RULE_ID.into(),
                scope: Some(RuleScope::Repository),
                options: serde_yaml::from_str(
                    "permanentPackages: [{name: example-library, reason: first-party}]",
                )
                .unwrap(),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let cooldown =
        dependabot_cooldown_policy::check_prepared(&root, &cfg, &files, &sources, None).unwrap();
    assert_eq!(cooldown.len(), 1, "{cooldown:?}");
    assert_eq!(cooldown[0].target.as_deref(), Some("cooldown.default-days"));
    assert!(cooldown[0].message.contains("update #4 (cargo)"));
    assert_eq!(cooldown[0].line, 21);
    assert_eq!(sources.physical_read_count(), 1);

    let pnpm = pnpm_release_age_policy::diagnostics_with_files_and_sources(
        &root, &cfg, &files, &sources, false,
    )
    .unwrap()
    .findings;
    assert!(pnpm.is_empty(), "{pnpm:?}");
    let cached = sources.parse_workflow_yaml(&files[0]).unwrap();
    assert!(cached["updates"][0]["cooldown"]["<<"].is_mapping());
    assert_eq!(sources.physical_read_count(), files.len());
    assert_eq!(sources.yaml_parse_count(), 1);
    let _ = &mut cfg;
}
