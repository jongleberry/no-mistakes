use super::super::*;
use super::test_filter;
use no_mistakes_core::config::v2::schema::{
    Project, RuleDef, RuleTestTargets, StringOrList, TestProjectPolicy,
};
use std::path::{Path, PathBuf};

fn root_fixture(path: &str) -> PathBuf {
    let mut parts = path.splitn(3, '/');
    let category = parts.next().unwrap_or(path);
    let sub = parts.next().unwrap_or("");
    let rest = parts.next().unwrap_or("");
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases")
        .join(category)
        .join(sub)
        .join("fixture");
    if !rest.is_empty() {
        p = p.join(rest);
    }
    no_mistakes_core::codebase::ts_resolver::normalize_path(&p)
}

#[test]
fn vitest_rule_target_uses_exact_project_globs() {
    let root = root_fixture("integration-tests/basic");
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        tests: RuleTestTargets {
            vitest: vec!["unit".to_string()],
            ..Default::default()
        },
        ..Default::default()
    });

    let filter = test_filter(&root, &config).unwrap();

    assert!(filter.is_match("backend/unit.test.mts"));
    assert!(!filter.is_match("integration/openai.test.mts"));
}

#[test]
fn vitest_rule_target_ignores_unknown_code_project_target() {
    let root = root_fixture("integration-tests/basic");
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        projects: vec!["missing".to_string()],
        tests: RuleTestTargets {
            vitest: vec!["unit".to_string()],
            ..Default::default()
        },
        ..Default::default()
    });

    let filter = test_filter(&root, &config).unwrap();

    assert!(filter.is_match("backend/unit.test.mts"));
    assert!(!filter.is_match("integration/openai.test.mts"));
}

#[test]
fn vitest_rule_target_combines_duplicate_project_names() {
    let root = root_fixture("integration-tests/duplicate-projects");
    let mut config = NoMistakesConfig::default();
    config.tests.vitest.configs = Some(StringOrList::Many(vec![
        "vitest.one.mts".to_string(),
        "vitest.two.mts".to_string(),
    ]));
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        tests: RuleTestTargets {
            vitest: vec!["unit".to_string()],
            ..Default::default()
        },
        ..Default::default()
    });

    let filter = test_filter(&root, &config).unwrap();

    assert!(filter.is_match("one/example.test.ts"));
    assert!(filter.is_match("two/example.test.ts"));
}

#[test]
fn vitest_rule_target_uses_configured_project_globs_without_loading_config() {
    let root = root_fixture("integration-tests/basic");
    let mut config = NoMistakesConfig::default();
    config.tests.vitest.configs = Some(StringOrList::One("missing.vitest.config.mts".to_string()));
    config.tests.vitest.projects.insert(
        "web".to_string(),
        TestProjectPolicy {
            include: vec!["web/**/*.test.ts".to_string()],
            exclude: vec!["web/**/*.skip.ts".to_string()],
            ..Default::default()
        },
    );
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        tests: RuleTestTargets {
            vitest: vec!["web".to_string()],
            ..Default::default()
        },
        ..Default::default()
    });

    let filter = test_filter(&root, &config).unwrap();

    assert!(filter.is_match("web/app.test.ts"));
    assert!(!filter.is_match("web/app.skip.ts"));
    assert!(!filter.is_match("backend/unit.test.mts"));
}

#[test]
fn vitest_rule_target_configured_project_overrides_loaded_duplicate() {
    let root = root_fixture("integration-tests/basic");
    let mut config = NoMistakesConfig::default();
    config.tests.vitest.projects.insert(
        "unit".to_string(),
        TestProjectPolicy {
            include: vec!["web/**/*.test.ts".to_string()],
            ..Default::default()
        },
    );
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        tests: RuleTestTargets {
            vitest: vec!["unit".to_string(), "openai".to_string()],
            ..Default::default()
        },
        ..Default::default()
    });

    let filter = test_filter(&root, &config).unwrap();

    assert!(filter.is_match("web/app.test.ts"));
    assert!(filter.is_match("integration/openai.test.mts"));
    assert!(!filter.is_match("backend/unit.test.mts"));
}

#[test]
fn playwright_rule_target_uses_exact_project_globs() {
    let root = root_fixture("integration-tests/basic");
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        tests: RuleTestTargets {
            playwright: vec!["pw-unit".to_string()],
            ..Default::default()
        },
        ..Default::default()
    });

    let filter = test_filter(&root, &config).unwrap();

    assert!(filter.is_match("playwright/unit/unit.spec.ts"));
    assert!(!filter.is_match("playwright/openai/openai.spec.ts"));
}

#[test]
fn vitest_rule_target_matches_unnamed_default_project() {
    let root = root_fixture("codebase-analysis/test-no-unmocked-dynamic-imports");
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        tests: RuleTestTargets {
            vitest: vec!["default".to_string()],
            ..Default::default()
        },
        ..Default::default()
    });

    let filter = test_filter(&root, &config).unwrap();

    assert!(filter.is_match("tests/good.test.mts"));
    assert!(!filter.is_match("src/unmocked-child.mts"));
}

#[test]
fn vitest_rule_target_rejects_unknown_project() {
    let root = root_fixture("integration-tests/basic");
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        tests: RuleTestTargets {
            vitest: vec!["missing".to_string()],
            ..Default::default()
        },
        ..Default::default()
    });

    let error = match test_filter(&root, &config) {
        Ok(_) => panic!("expected unknown project error"),
        Err(error) => error,
    };

    assert!(error.to_string().contains("unknown vitest project missing"));
}

#[test]
fn playwright_rule_target_rejects_unknown_project() {
    let root = root_fixture("integration-tests/basic");
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        tests: RuleTestTargets {
            playwright: vec!["missing".to_string()],
            ..Default::default()
        },
        ..Default::default()
    });

    let error = match test_filter(&root, &config) {
        Ok(_) => panic!("expected unknown project error"),
        Err(error) => error,
    };

    assert!(error
        .to_string()
        .contains("unknown playwright project missing"));
}

#[test]
fn vitest_rule_target_reports_missing_explicit_config() {
    let root = root_fixture("integration-tests/basic");
    let mut config = NoMistakesConfig::default();
    config.tests.vitest.configs = Some(StringOrList::One("missing.vitest.config.mts".to_string()));
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        tests: RuleTestTargets {
            vitest: vec!["unit".to_string()],
            ..Default::default()
        },
        ..Default::default()
    });

    let error = match test_filter(&root, &config) {
        Ok(_) => panic!("expected missing explicit config error"),
        Err(error) => error,
    };

    assert!(error.to_string().contains("vitest config does not exist"));
}

#[test]
fn playwright_rule_target_reports_missing_explicit_config() {
    let root = root_fixture("integration-tests/basic");
    let mut config = NoMistakesConfig::default();
    config.tests.playwright.configs = Some(StringOrList::One(
        "missing.playwright.config.mts".to_string(),
    ));
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        tests: RuleTestTargets {
            playwright: vec!["pw-unit".to_string()],
            ..Default::default()
        },
        ..Default::default()
    });

    let error = match test_filter(&root, &config) {
        Ok(_) => panic!("expected missing explicit config error"),
        Err(error) => error,
    };

    assert!(error
        .to_string()
        .contains("playwright config does not exist"));
}

#[test]
fn missing_project_rule_target_falls_back_to_config_globs() {
    let root = root_fixture("codebase-analysis/test-no-unmocked-dynamic-imports");
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        projects: vec!["missing".to_string()],
        ..Default::default()
    });

    let filter = test_filter(&root, &config).unwrap();

    assert!(filter.is_match("tests/good.test.mts"));
    assert!(!filter.is_match("src/unmocked-child.mts"));
}

#[test]
fn project_rule_target_does_not_require_vitest_config_loading() {
    let root = root_fixture("codebase-analysis/test-no-unmocked-dynamic-imports");
    let mut config = NoMistakesConfig::default();
    config.tests.vitest.configs = Some(StringOrList::One("missing.vitest.config.mts".to_string()));
    config.projects.insert(
        "tests".to_string(),
        Project {
            root: Some("tests".to_string()),
            include: vec!["good.test.mts".to_string()],
            ..Default::default()
        },
    );
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        projects: vec!["tests".to_string()],
        ..Default::default()
    });

    let filter = test_filter(&root, &config).unwrap();

    assert!(filter.is_match("tests/good.test.mts"));
    assert!(!filter.is_match("tests/bad.test.mts"));
}

#[test]
fn project_rule_target_matches_only_the_test_files_of_the_project() {
    let mut config = NoMistakesConfig::default();
    config
        .projects
        .insert("all".to_string(), Project::default());
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        projects: vec!["all".to_string()],
        ..Default::default()
    });

    let filter = test_filter(Path::new("."), &config).unwrap();

    assert!(filter.is_match("src/a.test.ts"));
    assert!(!filter.is_match("src/not-a-test.ts"));
}

#[test]
fn project_rule_target_keeps_the_selection_of_another_entry() {
    let mut config = NoMistakesConfig::default();
    config.projects.insert(
        "web".to_string(),
        Project {
            root: Some("web".to_string()),
            ..Default::default()
        },
    );
    let rule = super::super::super::RULE_ID.to_string();
    config.rules.push(RuleDef {
        rule: rule.clone(),
        projects: vec!["web".to_string()],
        ..Default::default()
    });
    config.rules.push(RuleDef {
        rule,
        scope: Some(no_mistakes_core::config::v2::schema::RuleScope::Repository),
        include: vec!["checks/**".to_string()],
        ..Default::default()
    });

    let filter = test_filter(Path::new("."), &config).unwrap();

    assert!(filter.is_match("web/a.test.ts"));
    assert!(filter.is_match("checks/price.ts"));
    assert!(!filter.is_match("web/a.ts"));
    assert!(!filter.is_match("api/a.test.ts"));
}

#[test]
fn project_rule_target_prefixes_default_include_and_exclude_with_root() {
    let mut config = NoMistakesConfig::default();
    config.projects.insert(
        "tests".to_string(),
        Project {
            root: Some("tests".to_string()),
            exclude: vec!["bad.test.mts".to_string()],
            ..Default::default()
        },
    );
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        projects: vec!["tests".to_string()],
        ..Default::default()
    });

    let filter = test_filter(Path::new("."), &config).unwrap();

    assert!(filter.is_match("tests/good.test.mts"));
    assert!(!filter.is_match("tests/bad.test.mts"));
    assert!(!filter.is_match("src/good.test.mts"));
}

#[test]
fn project_rule_target_keeps_root_exclude_unprefixed() {
    let mut config = NoMistakesConfig::default();
    config.projects.insert(
        "tests".to_string(),
        Project {
            root: Some(".".to_string()),
            exclude: vec!["src/generated.test.mts".to_string()],
            ..Default::default()
        },
    );
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        projects: vec!["tests".to_string()],
        ..Default::default()
    });

    let filter = test_filter(Path::new("."), &config).unwrap();

    assert!(filter.is_match("src/good.test.mts"));
    assert!(!filter.is_match("src/generated.test.mts"));
}

#[test]
fn project_rule_target_prefixes_rule_filters_with_project_root() {
    let mut config = NoMistakesConfig::default();
    config.projects.insert(
        "tests".to_string(),
        Project {
            root: Some("tests".to_string()),
            ..Default::default()
        },
    );
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        projects: vec!["tests".to_string()],
        include: vec!["good.test.mts".to_string()],
        exclude: vec!["generated.test.mts".to_string()],
        ..Default::default()
    });

    let filter = test_filter(Path::new("."), &config).unwrap();

    assert!(filter.is_match("tests/good.test.mts"));
    assert!(!filter.is_match("tests/generated.test.mts"));
    assert!(!filter.is_match("tests/other.test.mts"));
}

#[test]
fn a_bracket_project_root_is_a_folder_in_rule_and_project_globs() {
    let mut config = NoMistakesConfig::default();
    config.projects.insert(
        "tenant".to_string(),
        Project {
            root: Some("apps/[tenant]".to_string()),
            exclude: vec!["src/skipped/**".to_string()],
            ..Default::default()
        },
    );
    config.rules.push(RuleDef {
        rule: super::super::super::RULE_ID.to_string(),
        projects: vec!["tenant".to_string()],
        include: vec!["src/**/*.test.ts".to_string()],
        ..Default::default()
    });

    let filter = test_filter(&root_fixture("integration-tests/basic"), &config).unwrap();

    assert!(filter.is_match("apps/[tenant]/src/a.test.ts"));
    assert!(!filter.is_match("apps/[tenant]/src/skipped/a.test.ts"));
    assert!(!filter.is_match("apps/t/src/a.test.ts"));
}

#[test]
fn bun_selector_preserves_matching_broad_runs_in_combined_config() {
    let root = root_fixture("rules/test-no-unmocked-dynamic-imports/bun-overlap");
    let files = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    for (name, other) in [
        ("broad.yml", true),
        ("project.yml", true),
        ("outside.yml", false),
        ("broad-bun-only.yml", false),
        ("project-bun-only.yml", false),
        ("owner-no-setup.yml", true),
    ] {
        let config =
            no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(name))).unwrap();
        let prepared = prepared::prepare_inner(&root, &config, &files, &sources, None).unwrap();
        assert!(prepared.test_filter().is_match("shared.test.ts"));
        assert_eq!(
            prepared.runner_ownership("shared.test.ts"),
            (true, other),
            "{name}"
        );
    }
}
