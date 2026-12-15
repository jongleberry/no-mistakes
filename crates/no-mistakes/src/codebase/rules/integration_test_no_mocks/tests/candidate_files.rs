use super::super::*;
use crate::config::v2::{
    schema::{
        PlaywrightTestConfig, Project, RuleDef, RuleTestTargets, StringOrList, TestProjectPolicy,
        Tests, VitestConfig,
    },
    NoMistakesConfig,
};

#[test]
fn project_scoped_test_target_rules_intersect_project_and_test_filters() {
    let root = super::fixture("defaults");
    let unit = root.join("web/unit/example.test.mts");
    let integration = root.join("web/integration-tests/example.test.mts");
    let config = NoMistakesConfig {
        projects: std::collections::BTreeMap::from([(
            "web".to_string(),
            Project {
                root: Some("web".to_string()),
                ..Default::default()
            },
        )]),
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            projects: vec!["web".to_string()],
            tests: RuleTestTargets {
                vitest: vec!["integration".to_string()],
                ..Default::default()
            },
            ..Default::default()
        }],
        tests: Tests {
            vitest: VitestConfig {
                projects: std::collections::BTreeMap::from([(
                    "integration".to_string(),
                    TestProjectPolicy {
                        include: vec!["web/integration-tests/**/*.test.mts".to_string()],
                        ..Default::default()
                    },
                )]),
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    };
    let skip = super::super::super::skip_dir_set(&config);
    let target_roots = super::super::super::target_roots(&root, &config, &config.rules[0]);

    let files = candidate_files(
        &root,
        &config,
        &[
            unit,
            integration.clone(),
            root.join("api/integration-tests/example.test.mts"),
        ],
        &skip,
        &target_roots,
        &config.rules[0],
    );

    assert_eq!(files, vec![integration]);
}

#[test]
fn unreadable_playwright_dir_keeps_named_policy_fallback_while_resolved_empty_match_does_not() {
    let root = super::fixture("playwright-unreadable-dir");
    let spec = root.join("tests/e2e/users.spec.ts");
    let make_config = |file: &str| NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            tests: RuleTestTargets {
                playwright: vec!["desktop".to_string()],
                ..Default::default()
            },
            ..Default::default()
        }],
        tests: Tests {
            playwright: PlaywrightTestConfig {
                configs: Some(StringOrList::One(file.to_string())),
                projects: std::collections::BTreeMap::from([(
                    "desktop".to_string(),
                    TestProjectPolicy::default(),
                )]),
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    };

    for file in [
        "dynamic-dir.config.ts",
        "computed-dir.config.ts",
        "mixed.config.ts",
        "override.config.ts",
        "sibling.config.ts",
        "relative.config.ts",
    ] {
        let findings = check_with_files(&root, &make_config(file), std::slice::from_ref(&spec)).unwrap();
        assert_eq!(findings.len(), 1, "{file}: {findings:#?}");
        assert_eq!(findings[0].import.as_deref(), Some("msw"), "{file}");
    }

    for file in [
        "resolved-empty.config.ts",
        "filtered.config.ts",
        "ignored.config.ts",
        "inherited.config.ts",
        "uncertain-ignore.config.ts",
    ] {
        let findings = check_with_files(&root, &make_config(file), std::slice::from_ref(&spec)).unwrap();
        assert!(findings.is_empty(), "{file}: {findings:#?}");
    }
}
