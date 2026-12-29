mod deferred_suppression;
mod delegated_effort;
mod effort;
mod entry_failure;
mod static_values;
mod tracked_routes;
use super::options::Options;
use super::*;
pub(super) use no_mistakes_core::codebase::rules::nextjs_redirect_destinations::{
    advisories_with_files, advisories_with_files_and_sources, check, check_with_files,
    check_with_files_and_sources, check_with_files_sources_and_snapshot,
    diagnostics_with_files_and_sources,
};
use no_mistakes_core::config::v2::{
    schema::{Project, RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::{Path, PathBuf};

pub(super) fn fixture(name: &str) -> PathBuf {
    crate::test_support::ensure_installed();
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/nextjs-redirect-destinations/fixture")
            .join(name),
    )
}

pub(super) fn config(options_yaml: &str) -> NoMistakesConfig {
    crate::test_support::ensure_installed();
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(options_yaml).unwrap(),
        ..Default::default()
    });
    config
}

pub(super) fn fixture_files(root: &Path) -> Vec<PathBuf> {
    no_mistakes_core::codebase::ts_source::walk_files(root, &[])
}

pub(super) fn run(name: &str, options_yaml: &str) -> Vec<RuleFinding> {
    let root = fixture(name);
    let cfg = config(options_yaml);
    validate_options(&cfg.rules[0]).unwrap();
    check_with_files(&root, &cfg, &fixture_files(&root)).unwrap()
}

fn messages(findings: &[RuleFinding]) -> Vec<&str> {
    findings
        .iter()
        .map(|finding| finding.message.as_str())
        .collect()
}

#[test]
fn pass_fixture_accepts_existing_page_and_skips_external_destinations() {
    let findings = run("pass", "{}");
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn pass_group_unwraps_groups_and_slots() {
    assert!(run("pass-group", "{}").is_empty());
}

#[test]
fn fail_missing_flags_unknown_destination() {
    let findings = run("fail-missing", "{}");
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, RULE_ID);
    assert_eq!(findings[0].file, "next.config.ts");
    assert!(findings[0].message.contains("redirect destination '/gone'"));
    assert!(findings[0].message.contains("app/**/page.tsx"));
}

#[test]
fn skip_private_flags_underscore_segment_pages() {
    let findings = run("skip-private", "{}");
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0]
        .message
        .contains("redirect destination '/secret'"));
}

#[test]
fn dynamic_matches_slug_and_catch_all_routes() {
    assert!(run("dynamic", "{}").is_empty());
}

#[test]
fn rewrite_fail_flags_nested_rewrite_destinations() {
    let findings = run("rewrite-fail", "{}");
    let body = messages(&findings).join("\n");
    assert_eq!(findings.len(), 3, "{findings:?}");
    assert!(body.contains("rewrite destination '/missing-before'"));
    assert!(body.contains("rewrite destination '/missing-after'"));
    assert!(body.contains("rewrite destination '/missing-fallback'"));
}

#[test]
fn include_rewrites_false_skips_rewrite_destinations() {
    let findings = run("rewrite-fail", "{ includeRewrites: false }");
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn fail_extractor_flags_unparsed_redirects_and_rewrites() {
    let findings = run("fail-extractor", "{}");
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert!(findings.iter().any(|finding| finding
        .message
        .contains("could not locate the redirects() body")));
    assert!(findings.iter().any(|finding| finding
        .message
        .contains("could not locate the rewrites() body")));
}

#[test]
fn constant_destination_is_resolved() {
    assert!(run("dest-non-string", "{}").is_empty());
}

#[test]
fn custom_config_path_and_app_root() {
    let findings = run(
        "custom-app-root",
        "{ configPath: configs/next.config.ts, appRoot: src/app }",
    );
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn next_config_mjs_and_js_are_discovered() {
    assert!(run("config-mjs", "{}").is_empty());
    assert!(run("config-js", "{}").is_empty());
}

#[test]
fn disable_file_comment_skips_the_config() {
    assert!(run("disable-file", "{}").is_empty());
}

#[test]
fn missing_next_config_is_silent() {
    assert!(run("no-config", "{}").is_empty());
}

#[test]
fn empty_redirects_body_is_silent() {
    assert!(run("empty-redirects", "{}").is_empty());
}

#[test]
fn coverage_shapes_accepts_class_and_arrow_configs() {
    assert!(run("coverage-shapes", "{}").is_empty());
}

#[test]
fn check_and_public_dispatch_use_the_same_fixtures() {
    let root = fixture("fail-missing");
    let findings = check(&root, &config("{}")).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");

    let dispatched = no_mistakes_core::codebase::rules::run_filesystem_rules(
        &root,
        Some(&root.join(".no-mistakes.yml")),
    )
    .unwrap();
    assert_eq!(dispatched.len(), 1, "{dispatched:?}");
}

#[test]
fn options_default_enables_rewrites() {
    assert!(Options::default().include_rewrites);
}

#[test]
fn blank_config_path_falls_back_to_default_names() {
    assert!(run("pass", "{ configPath: '   ' }").is_empty());
}

#[test]
fn absolute_config_path_is_resolved() {
    let root = fixture("pass");
    let abs = root.join("next.config.ts");
    let options = format!("{{ configPath: \"{}\" }}", abs.display());
    let findings = check_with_files(&root, &config(&options), &fixture_files(&root)).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn unknown_config_path_is_silent() {
    assert!(run("pass", "{ configPath: missing.config.ts }").is_empty());
}

#[test]
fn unreadable_config_path_reports_residual() {
    let root = fixture("pass");
    let missing = root.join("nope.config.ts");
    let findings =
        check_with_files(&root, &config("{ configPath: nope.config.ts }"), &[missing]).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].file, "nope.config.ts");
    assert!(findings[0].message.contains("could not read config"));
}

#[test]
fn blank_app_root_uses_default_app_directory() {
    let findings = run("fail-missing", "{ appRoot: ' ./ ' }");
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("expected app/**/page.tsx"));
}

#[test]
fn app_root_label_normalizes_slashes() {
    let findings = run("fail-missing", r#"{ appRoot: "src\\app" }"#);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("expected src/app/**/page.tsx"));
}

#[test]
fn invalid_include_glob_is_an_error() {
    let root = fixture("pass");
    let mut config = config("{}");
    config.rules[0].include = vec!["[".to_string()];
    let error = check_with_files(&root, &config, &fixture_files(&root)).unwrap_err();
    assert!(
        error.to_string().contains("include contains invalid glob"),
        "{error:#}"
    );
}

#[test]
fn project_scope_uses_configured_root_not_web() {
    let root = fixture("custom-app-root");
    let mut config = NoMistakesConfig::default();
    config.projects.insert(
        "frontend".to_string(),
        Project {
            root: Some(".".to_string()),
            ..Default::default()
        },
    );
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        projects: vec!["frontend".to_string()],
        options: serde_yaml::from_str("{ configPath: configs/next.config.ts, appRoot: src/app }")
            .unwrap(),
        ..Default::default()
    });
    let findings = check_with_files(&root, &config, &fixture_files(&root)).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}
