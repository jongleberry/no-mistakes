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
        Some(&VisiblePathSnapshot::new(&root)),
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
        "commonjs-write.config.ts",
        "commonjs-call.config.ts",
        "dynamic-match.config.ts",
        "commonjs-alias.config.ts",
        "mutated.config.ts",
        "opaque.config.ts",
        "merged.config.ts",
        "merged-ignore.config.ts",
        "override.config.ts",
        "sibling.config.ts",
        "relative.config.ts",
    ] {
        let findings =
            check_with_files(&root, &make_config(file), std::slice::from_ref(&spec)).unwrap();
        assert_eq!(findings.len(), 1, "{file}: {findings:#?}");
        assert_eq!(findings[0].import.as_deref(), Some("msw"), "{file}");
    }

    for (file, expected) in [
        ("a*.config.ts", 1),
        ("explicit pair", 1),
        ("missing.config.ts", 1),
        ("represented.config.ts", 0),
        ("absent.config.ts", 0),
        ("dynamic-name.config.ts", 1),
    ] {
        let mut config = make_config(file);
        if file == "explicit pair" {
            config.tests.playwright.configs = Some(StringOrList::Many(vec![
                "absent.config.ts".into(),
                "another.config.ts".into(),
            ]));
        }
        config.rules[0].tests.playwright.push("mobile".to_string());
        config
            .tests
            .playwright
            .projects
            .insert("mobile".to_string(), TestProjectPolicy::default());
        let findings = check_with_files(&root, &config, std::slice::from_ref(&spec)).unwrap();
        assert_eq!(findings.len(), expected, "{file}: {findings:#?}");
    }

    let bracket = root.join("tests/e2e/a].spec.ts");
    let findings =
        check_with_files(&root, &make_config("empty-class.config.ts"), &[bracket]).unwrap();
    assert_eq!(findings.len(), 1, "{findings:#?}");

    for file in [
        "resolved-empty.config.ts",
        "undefined-match.config.ts",
        "undefined-ignore.config.ts",
        "undefined-spread.config.ts",
        "commonjs-type.config.ts",
        "local.config.ts",
        "commonjs.config.ts",
        "wrapped.config.ts",
        "filtered.config.ts",
        "ignored.config.ts",
        "inherited.config.ts",
        "uncertain-ignore.config.ts",
    ] {
        let findings =
            check_with_files(&root, &make_config(file), std::slice::from_ref(&spec)).unwrap();
        assert!(findings.is_empty(), "{file}: {findings:#?}");
    }
}

#[test]
fn unknown_directory_checks_native_and_portable_regex_paths() {
    use crate::codebase::ts_resolver::TsConfigCatalog;
    use crate::integration_tests::{
        project_config::{load_with_directory_policy, DirectoryPolicy},
        types::Framework,
    };
    let root = super::fixture("playwright-unreadable-dir");
    let native = r"C:\repo\tests\e2e\users.spec.ts";
    let portable = "C:/repo/tests/e2e/users.spec.ts";
    for (file, expected) in [
        ("native-match.config.ts", true),
        ("native-ignore.config.ts", false),
    ] {
        let config = StringOrList::One(file.to_string());
        let projects = load_with_directory_policy(
            &root,
            Framework::Playwright,
            Some(&config),
            &[root.join(file)],
            &TsConfigCatalog::forced(&root, Default::default(), None),
            DirectoryPolicy::KnownOnly(&std::cell::OnceCell::new()),
            &Default::default(),
        )
        .unwrap();
        let patterns = &projects[0].directory_fallback.as_ref().unwrap().patterns;
        assert_eq!(
            patterns.may_match_paths(native, portable),
            expected,
            "{file}"
        );
        assert_eq!(
            patterns.may_match_paths(portable, portable),
            !expected,
            "{file}"
        );
    }
}

#[test]
fn every_entry_uses_the_projects_loaded_for_the_request() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/options-audit/fixture/issue-8749"),
    );
    let path = root.join("mocks-runner-config.yml");
    let mut config = crate::config::v2::load_v2_config(&root, Some(&path)).unwrap();
    let files = VisiblePathSnapshot::new(&root).paths_for(&root);
    let findings = |config: &NoMistakesConfig| check_with_files(&root, config, &files).unwrap();

    let tsconfig = crate::codebase::test_discovery::resolve_tsconfig_lossy(&root, &files);
    config
        .runner_projects
        .set(runner_projects(&root, &config, &files, &tsconfig));
    assert!(!findings(&config).is_empty());

    // The runner config is still on disk, so a second read would find it.
    config
        .runner_projects
        .set(runner_projects(&root, &config, &[], &tsconfig));
    assert!(findings(&config).is_empty());
}
