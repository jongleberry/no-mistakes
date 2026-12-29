use super::*;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::config::v2::schema::{NoMistakesConfig, Project, ProjectType, RuleDef};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    crate::test_support::ensure_installed();
    no_mistakes_core::codebase::rules::nextjs_no_api_routes::check(root, config)
}

fn check_with_facts(
    root: &Path,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
) -> anyhow::Result<Vec<RuleFinding>> {
    check_with_facts_for_aggregate(root, config, facts, None, false)
}

fn fixture() -> PathBuf {
    crate::test_support::ensure_installed();
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/no-nextjs-api-routes/fixture")
}

fn config() -> NoMistakesConfig {
    crate::test_support::ensure_installed();
    let mut config = NoMistakesConfig::default();
    config.projects.insert(
        "web".to_string(),
        Project {
            type_: Some(ProjectType::Nextjs),
            root: Some("web".to_string()),
            ..Default::default()
        },
    );
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        projects: vec!["web".to_string()],
        ..Default::default()
    });
    config
}

#[test]
fn reports_app_and_pages_api_routes() {
    let root = fixture();
    let findings = check(&root, &config()).unwrap();
    let files: Vec<_> = findings
        .iter()
        .map(|finding| finding.file.as_str())
        .collect();

    assert_eq!(
        files,
        vec![
            "web/app/api/users/route.ts",
            "web/pages/api/legacy.ts",
            "web/src/app/rss/route.ts",
            "web/src/pages/api/status.ts",
        ]
    );
}

#[test]
fn disable_line_comment_suppresses_route_file() {
    let root = fixture();
    let findings = check(&root, &config()).unwrap();

    assert!(!findings
        .iter()
        .any(|finding| finding.file == "web/app/api/inline/route.ts"));
}

#[test]
fn generic_runner_checks_nextjs_api_routes() {
    let root = fixture();
    let findings = no_mistakes_core::codebase::rules::run_check(
        &root,
        Some(&root.join(".no-mistakes.yml")),
        None,
    )
    .unwrap();

    assert_eq!(findings.len(), 4);
}

#[test]
fn fact_runner_checks_nextjs_api_routes() {
    let root = fixture();
    let files = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
    let facts = no_mistakes_core::codebase::check_facts::collect_check_facts(
        &root,
        files,
        no_mistakes_core::codebase::check_facts::CheckFactPlan {
            source: true,
            ..Default::default()
        },
    );
    let findings = no_mistakes_core::codebase::rules::run_check_with_facts(
        &root,
        Some(&root.join(".no-mistakes.yml")),
        None,
        &facts,
    )
    .unwrap();

    assert_eq!(findings.len(), 4);
}

#[test]
fn fact_runner_reports_invalid_rule_include_globs() {
    let root = fixture();
    let mut config = config();
    config.rules[0].include = vec!["[".to_string()];

    let error = check_with_facts(&root, &config, &CheckFactMap::default()).unwrap_err();

    assert!(
        error
            .to_string()
            .contains("rule `nextjs-no-api-routes` include contains invalid glob"),
        "{error:#}"
    );
}

#[test]
fn direct_runner_reports_file_read_errors() {
    let root = fixture();
    let missing = root.join("web/app/api/missing/route.ts");
    let err = check_files(&root, &config(), &[missing]).unwrap_err();

    assert!(err.to_string().contains("failed to read"), "{err:?}");
}

#[test]
fn direct_runner_does_not_read_non_route_files() {
    let root = fixture();
    let missing = root.join("web/app/missing-page.tsx");
    let findings = check_files(&root, &config(), &[missing]).unwrap();

    assert!(findings.is_empty());
}
