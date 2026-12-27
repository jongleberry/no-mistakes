use super::{check, check_with_files, diagnostics_with_files_and_sources, RULE_ID};
use crate::codebase::rules::source_store_for_files;
use crate::codebase::ts_source::discover_files;
use crate::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::PathBuf;

fn fixture(scenario: &str) -> (PathBuf, NoMistakesConfig, Vec<PathBuf>) {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/docker-build-secrets/fixture")
            .join(scenario),
    );
    let config =
        serde_yaml::from_str(&std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let files = discover_files(&root, &[]);
    (root, config, files)
}

fn raw(scenario: &str) -> Vec<RuleFinding> {
    let (root, config, files) = fixture(scenario);
    let sources = source_store_for_files(&files);
    crate::test_support::registered::docker(&root, &config, &files, &sources).unwrap()
}

#[test]
fn detects_dockerfiles_build_push_args_and_shell_scripts() {
    let findings = raw("fail");
    assert_eq!(findings.len(), 6, "{findings:?}");
    assert!(findings.iter().all(|f| f.rule == RULE_ID));
    assert!(findings
        .iter()
        .any(|f| f.file == "Dockerfile" && f.message.contains("ARG SENTRY_AUTH_TOKEN")));
    assert!(findings
        .iter()
        .any(|f| f.file == "Dockerfile" && f.message.contains("ENV API_KEY")));
    assert!(findings
        .iter()
        .any(|f| f.file == ".github/workflows/web-build.yml" && f.message.contains("build-args")));
    assert!(findings
        .iter()
        .any(|f| f.file == ".github/workflows/cli-build.yml"
            && f.message.contains("docker buildx build")));
    assert!(findings
        .iter()
        .any(|f| f.file == ".github/actions/build-web/action.yml"
            && f.message.contains("SENTRY_AUTH_TOKEN")));
    assert!(findings
        .iter()
        .any(|f| f.file == "scripts/build.sh" && f.message.contains("docker build")));
}

#[test]
fn clean_fixtures_excluded_paths_and_inactive_config_report_nothing() {
    let (root, mut config, files) = fixture("pass");
    assert!(check(&root, &config).unwrap().is_empty());

    config.rules[0].options =
        serde_yaml::from_str("secretNames: []\nreportSecretExpressions: false").unwrap();
    assert!(check_with_files(&root, &config, &files).unwrap().is_empty());
}

#[test]
fn suppressions_custom_message_and_missing_files_behave_as_configured() {
    let (root, mut config, files) = fixture("suppression");
    let sources = source_store_for_files(&files);
    let raw = diagnostics_with_files_and_sources(&root, &config, &files, &sources, true).unwrap();
    assert_eq!(raw.findings.len(), 4, "{:?}", raw.findings);
    let visible = check(&root, &config).unwrap();
    assert_eq!(visible.len(), 1, "{visible:?}");
    assert_eq!(visible[0].line, 9);

    config.rules[0].message = Some("Custom docker secret message.".to_owned());
    let custom =
        diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
    assert_eq!(custom.findings.len(), 1);
    assert!(custom.findings[0]
        .message
        .starts_with("Custom docker secret message. "));

    let (root_unres, config_unres, mut files_unres) = fixture("unresolved");
    files_unres.push(root_unres.join("Dockerfile.missing"));
    files_unres.push(root_unres.join(".github/workflows/missing.yml"));
    let sources_unres = source_store_for_files(&files_unres);
    let out = diagnostics_with_files_and_sources(
        &root_unres,
        &config_unres,
        &files_unres,
        &sources_unres,
        false,
    )
    .unwrap();
    assert!(out.findings.is_empty());
    assert_eq!(out.advisories.len(), 4, "{:?}", out.advisories);
}

#[test]
fn invalid_options_fail_validation() {
    let (root, mut config, files) = fixture("pass");
    let sources = source_store_for_files(&files);
    for bad in [
        "unknownOption: true",
        "secretNames: [\"BAD-NAME\"]",
        "buildPushActions: [\"docker/build-push-action@v6\"]",
        "dockerfileGlobs: [\"\"]",
    ] {
        config.rules[0].options = serde_yaml::from_str(bad).unwrap();
        assert!(super::validate_rule(&config.rules[0]).is_err(), "{bad}");
        let err = diagnostics_with_files_and_sources(&root, &config, &files, &sources, true)
            .err()
            .expect("invalid options must fail");
        assert!(err.to_string().contains(RULE_ID), "{err}");
    }

    let (edge_root, edge_config, edge_files) = fixture("actions-edge");
    let edge_sources = source_store_for_files(&edge_files);
    let edge_out = diagnostics_with_files_and_sources(
        &edge_root,
        &edge_config,
        &edge_files,
        &edge_sources,
        false,
    )
    .unwrap();
    assert_eq!(edge_out.findings.len(), 1, "{:?}", edge_out.findings);
    assert_eq!(edge_out.findings[0].file, "actions/custom/action.yml");
    assert!(edge_out.advisories.is_empty(), "{:?}", edge_out.advisories);

    let (fail_root, mut fail_config, fail_files) = fixture("fail");
    assert!(super::validate_rule(&fail_config.rules[0]).is_ok());
    fail_config.rules[0].exclude = vec!["scripts/build.sh".to_owned()];
    let fail_sources = source_store_for_files(&fail_files);
    let filtered = crate::test_support::registered::docker(
        &fail_root,
        &fail_config,
        &fail_files,
        &fail_sources,
    )
    .unwrap();
    assert!(!filtered.iter().any(|f| f.file == "scripts/build.sh"));
}
