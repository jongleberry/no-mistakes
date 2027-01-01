use super::test_api::{check_with_facts, check_with_prepared_facts};
use super::*;
use crate::test_support::playwright_fixture_path as fixture_path;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::RuleFinding;
use no_mistakes_core::config::v2::schema::{RuleDef, RuleScope, RuleTestTargets};

mod multi_frontend_apps;

fn config_with_rule(rule: &str) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: rule.to_string(),
            scope: Some(RuleScope::Repository),
            ..RuleDef::default()
        }],
        ..NoMistakesConfig::default()
    }
}

fn config_with_targeted_rules(rules: Vec<(&str, Vec<&str>)>) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: rules
            .into_iter()
            .map(|(rule, targets)| RuleDef {
                rule: rule.to_string(),
                scope: Some(RuleScope::Repository),
                tests: RuleTestTargets {
                    playwright: targets.into_iter().map(str::to_string).collect(),
                    ..RuleTestTargets::default()
                },
                ..RuleDef::default()
            })
            .collect(),
        ..NoMistakesConfig::default()
    }
}

fn html_id_rule_composition_findings(name: &str) -> Vec<RuleFinding> {
    let source = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/playwright/html-id-rule-composition")
        .join(name);
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();

    check(&root, None, &config).unwrap()
}

#[test]
fn html_id_uniqueness_does_not_enable_coverage_in_standalone_checks() {
    let findings = html_id_rule_composition_findings("html-disabled-unique");
    assert!(findings.is_empty(), "{findings:?}");

    let findings = html_id_rule_composition_findings("html-disabled-duplicate");
    assert!(
        findings.iter().any(|finding| {
            finding.rule == PLAYWRIGHT_UNIQUE_HTML_IDS
                && finding.target.as_deref() == Some("id=duplicate-disabled")
        }),
        "{findings:?}"
    );
    assert!(
        findings
            .iter()
            .all(|finding| finding.rule == PLAYWRIGHT_UNIQUE_HTML_IDS),
        "{findings:?}"
    );

    let findings = html_id_rule_composition_findings("html-enabled-unique");
    assert!(
        findings.iter().any(|finding| {
            finding.rule == PLAYWRIGHT_COVERAGE
                && finding.target.as_deref() == Some("id=unique-enabled")
        }),
        "{findings:?}"
    );

    for (fixture, target) in [
        ("explicit-id-test-attribute", "id=explicit-test-id"),
        ("explicit-id-component-mapping", "id=explicit-component-id"),
    ] {
        let findings = html_id_rule_composition_findings(fixture);
        assert!(
            findings.iter().any(|finding| {
                finding.rule == PLAYWRIGHT_COVERAGE && finding.target.as_deref() == Some(target)
            }),
            "{fixture}: {findings:?}"
        );
    }
}

#[test]
fn low_html_id_uniqueness_keeps_literal_findings_when_coverage_html_ids_are_disabled() {
    let source = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/playwright/html-id-rule-composition/html-disabled-duplicate");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let default = check(&root, None, &config).unwrap();
    assert!(default.iter().any(|finding| {
        finding.rule == PLAYWRIGHT_UNIQUE_HTML_IDS
            && finding.target.as_deref() == Some("id=duplicate-disabled")
    }));

    let html_rule = config
        .rules
        .iter_mut()
        .find(|rule| rule.rule == PLAYWRIGHT_UNIQUE_HTML_IDS)
        .unwrap();
    html_rule.resolved_analysis = Some(no_mistakes_core::config::v2::EffectiveRuleAnalysis {
        effort: no_mistakes_core::config::v2::Effort::Low,
        unanalyzable: no_mistakes_core::config::v2::Unanalyzable::Report,
    });
    assert_eq!(check(&root, None, &config).unwrap(), default);
}

#[test]
fn standalone_low_html_id_uniqueness_reports_indirection_without_html_coverage() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/check-runner/playwright-unique-html-ids/fixture/effort-low"),
    );
    let config_path = root.join(".no-mistakes-report.yml");
    let mut config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&config_path)).unwrap();
    // This lower-level API consumes the certified policy. The check-runner
    // fixture tests exercise configuration preparation and adopter registration.
    config.rules[0].resolved_analysis = Some(no_mistakes_core::config::v2::EffectiveRuleAnalysis {
        effort: no_mistakes_core::config::v2::Effort::Low,
        unanalyzable: no_mistakes_core::config::v2::Unanalyzable::Report,
    });
    let findings = check(&root, Some(&config_path), &config).unwrap();
    let indirect: Vec<_> = findings
        .iter()
        .filter(|finding| finding.message.contains("unanalyzable at effort low"))
        .collect();
    // Standalone returns raw findings; aggregate check-runner tests verify
    // suppression of the three directive-controlled sites in this fixture.
    assert_eq!(indirect.len(), 5, "{findings:?}");
    for finding in indirect {
        assert_eq!(finding.rule, PLAYWRIGHT_UNIQUE_HTML_IDS);
        assert!(
            finding.file.ends_with("derived-a.tsx")
                || finding.file.ends_with("derived-b.tsx")
                || finding.file.ends_with("suppressed.tsx")
                || finding.file.ends_with("suppressed-file.tsx")
        );
        assert!(!std::path::Path::new(&finding.file).is_absolute());
        assert!(finding.message.contains("literal HTML id"));
    }
    assert_eq!(
        findings
            .iter()
            .filter(|finding| finding.target.as_deref() == Some("id=literal-duplicate"))
            .count(),
        2,
    );
}

#[test]
fn html_id_uniqueness_on_one_target_does_not_widen_another_targets_coverage() {
    let findings = html_id_rule_composition_findings("multi-project-isolation");

    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn aggregate_playwright_rule_parses_each_source_file_once() {
    let source = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/parser-count/playwright"),
    );
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let snapshot =
        std::sync::Arc::new(no_mistakes_core::playwright::fsutil::VisiblePathSnapshot::new(&root));
    let visible_paths = snapshot.paths_for(&root);
    let config =
        no_mistakes_core::config::v2::load_v2_config_from_visible(&root, None, &visible_paths)
            .unwrap();
    let files = no_mistakes_core::codebase::ts_source::discover_files_from_visible(
        &root,
        &config.filesystem.skip_directories,
        &visible_paths,
    );

    no_mistakes_core::ast::begin_parse_count(&root);
    let paths = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let tsconfig =
        no_mistakes_core::codebase::ts_resolver::resolve_tsconfig_from_visible_and_sources(
            None, &root, &paths, &sources,
        )
        .unwrap();
    let prepared = prepare_from_snapshot(
        &root,
        None,
        &config,
        std::sync::Arc::clone(&snapshot),
        std::sync::Arc::new(tsconfig),
    )
    .unwrap()
    .expect("fixture enables a Playwright rule");
    let facts = no_mistakes_core::codebase::check_facts::collect_check_facts_with_graph_files_and_playwright(
        &root,
        files,
        Vec::new(),
        no_mistakes_core::codebase::check_facts::CheckFactPlan::default(),
        Some(prepared.fact_plan()),
    );
    let findings = check_with_prepared_facts(&root, None, &config, &facts, &prepared).unwrap();
    let counts = no_mistakes_core::ast::finish_parse_count(&root);
    let expected = [
        root.join("app/Widget.tsx"),
        root.join("app/page.tsx"),
        root.join("playwright.config.ts"),
        root.join("playwright.helper.ts"),
        root.join("tests/home.spec.ts"),
    ];

    assert!(
        findings.iter().all(|finding| !finding.file.is_empty()),
        "{findings:?}"
    );
    assert_eq!(counts.len(), expected.len(), "{counts:?}");
    assert!(counts.values().all(|count| *count == 1), "{counts:?}");
    for file in expected {
        assert_eq!(counts.get(&file), Some(&1), "{counts:?}");
    }
}

#[test]
fn configured_is_false_without_playwright_rules() {
    let config = NoMistakesConfig::default();

    assert!(!configured(&config));
    assert!(fact_plan(
        &fixture_path(&["nextjs-coverage", "covered"]),
        None,
        &config
    )
    .unwrap()
    .is_none());
    assert!(check(
        &fixture_path(&["nextjs-coverage", "covered"]),
        None,
        &config
    )
    .unwrap()
    .is_empty());
}

#[test]
fn check_reports_coverage_without_shared_facts() {
    let root = fixture_path(&["nextjs-coverage", "uncovered"]);
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();

    let findings = check(&root, None, &config).unwrap();

    assert!(findings
        .iter()
        .any(|finding| finding.rule == PLAYWRIGHT_COVERAGE));
}

// Regression tests for #343: `getByTestId(...)` resolution when the Playwright
// config's `testIdAttribute` is hidden in a helper or differs from the configured
// `selectors.testIds`.

#[test]
fn helper_wrapped_config_falls_back_to_configured_test_ids() {
    // The Playwright config is `defineConfig(createPlaywrightConfig({...}))`, so
    // `testIdAttribute: 'data-pw'` (set inside the helper) is not readable. The
    // fallback resolves `getByTestId('save')` against the configured testIds
    // (data-pw), so `data-pw="save"` is covered and there are no findings.
    let root = fixture_path(&["nextjs-coverage", "helper-config-testid"]);
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();

    let findings = check(&root, None, &config).unwrap();

    assert!(
        findings.is_empty(),
        "expected the data-pw selector to be covered via the testIds fallback, got {findings:?}"
    );
}

#[test]
fn readable_test_id_attribute_wins_over_configured_test_ids() {
    // The config statically sets `testIdAttribute: 'data-qa'`, which beats the
    // `selectors.testIds` (data-pw) fallback. `getByTestId('save')` therefore
    // resolves to data-qa and does NOT cover `data-pw="save"`.
    let root = fixture_path(&["nextjs-coverage", "readable-testid-mismatch"]);
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();

    let findings = check(&root, None, &config).unwrap();

    assert!(
        findings
            .iter()
            .any(|finding| finding.message.contains(r#"[data-pw="save"]"#)),
        "expected the data-pw selector to be uncovered, got {findings:?}"
    );
}

#[test]
fn explicit_test_id_attribute_override_beats_readable_config() {
    // The fixture's `.no-mistakes.yml` sets `tests.playwright.testIdAttribute:
    // data-pw`, which overrides even the statically-read `data-qa`, restoring
    // coverage of `data-pw="save"`.
    let root = fixture_path(&["nextjs-coverage", "override-testid-attribute"]);
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();

    let findings = check(&root, None, &config).unwrap();

    assert!(
        findings.is_empty(),
        "expected the testIdAttribute override to cover the selector, got {findings:?}"
    );
}

#[test]
fn check_with_facts_returns_empty_when_disabled() {
    let root = fixture_path(&["nextjs-coverage", "covered"]);
    let config = NoMistakesConfig::default();
    let facts = CheckFactMap::default();

    let findings = check_with_facts(&root, None, &config, &facts).unwrap();

    assert!(findings.is_empty());
}

#[test]
fn check_reports_analysis_errors_without_shared_facts() {
    let root = fixture_path(&["scan-config", "json"]);
    let config = config_with_rule(PLAYWRIGHT_COVERAGE);

    let error = check(&root, None, &config).unwrap_err();

    assert!(error.to_string().contains("no Next.js page routes found"));
}

#[test]
fn check_unique_rules_do_not_require_nextjs_routes() {
    let root = fixture_path(&["scan-config", "json"]);
    let config = config_with_rule(PLAYWRIGHT_UNIQUE_TEST_IDS);

    let findings = check(&root, None, &config).unwrap();

    assert!(findings.is_empty());
}

#[test]
fn check_with_facts_falls_back_when_shared_playwright_facts_are_missing() {
    let root = fixture_path(&["nextjs-coverage", "covered"]);
    let config = config_with_rule(PLAYWRIGHT_COVERAGE);
    let facts = CheckFactMap::default();

    let findings = check_with_facts(&root, None, &config, &facts).unwrap();

    assert!(findings.is_empty());
}

#[test]
fn check_with_facts_unique_rules_do_not_require_nextjs_routes() {
    let root = fixture_path(&["scan-config", "json"]);
    let config = config_with_rule(PLAYWRIGHT_UNIQUE_TEST_IDS);
    let facts = CheckFactMap::default();

    let findings = check_with_facts(&root, None, &config, &facts).unwrap();

    assert!(findings.is_empty());
}

#[test]
fn check_with_facts_unique_rules_propagate_analysis_errors() {
    let root = fixture_path(&["playwright", "missing-config"]);
    let error = check_with_facts(
        &root,
        Some(&root.join(".no-mistakes.yml")),
        &config_with_rule(PLAYWRIGHT_UNIQUE_TEST_IDS),
        &CheckFactMap::default(),
    )
    .unwrap_err();

    assert!(error
        .to_string()
        .contains("Playwright config does not exist"));
}

#[test]
fn rule_selections_merge_rules_by_playwright_target() {
    let config = config_with_targeted_rules(vec![
        (PLAYWRIGHT_COVERAGE, vec!["web"]),
        (PLAYWRIGHT_UNIQUE_TEST_IDS, vec!["web", "storybook"]),
        (PLAYWRIGHT_UNIQUE_HTML_IDS, vec!["storybook"]),
        (PLAYWRIGHT_PREFER_TEST_ID_LOCATORS, vec!["web"]),
    ]);

    let selections = rule_selections(&config, &[]).unwrap();

    assert_eq!(selections.len(), 2);
    let web = selections
        .iter()
        .find(|selection| selection.playwright_project.as_deref() == Some("web"))
        .expect("web selection");
    assert!(web.coverage);
    assert!(web.unique_test_ids);
    assert!(!web.unique_html_ids);
    assert!(web.prefer_test_id_locators);
    let storybook = selections
        .iter()
        .find(|selection| selection.playwright_project.as_deref() == Some("storybook"))
        .expect("storybook selection");
    assert!(!storybook.coverage);
    assert!(storybook.unique_test_ids);
    assert!(storybook.unique_html_ids);
    assert!(!storybook.prefer_test_id_locators);
}
