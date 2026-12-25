use super::*;
use std::path::Path;

fn runner_fixture(kind: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports-runner-executions")
            .join(kind),
    )
}

fn every_path(root: &Path, config_file: Option<&str>) -> Vec<Vec<RuleFinding>> {
    let path = config_file.map(|file| root.join(file));
    let config = crate::config::v2::load_v2_config(root, path.as_deref()).unwrap();
    let files = crate::codebase::ts_source::discover_files(root, &[]);
    let facts = crate::codebase::check_facts::collect_check_facts(
        root,
        files,
        crate::codebase::check_facts::CheckFactPlan {
            imports: true,
            dynamic_imports: true,
            source: true,
            ..Default::default()
        },
    );
    vec![
        check(root, &config, None).unwrap(),
        check_with_facts(root, &config, None, &facts).unwrap(),
        crate::codebase::rules::run_check_with_facts(root, path.as_deref(), None, &facts).unwrap(),
    ]
}

#[test]
fn literal_jest_root_dir_reanchors_root_dir_matchers() {
    let root = runner_fixture("jest-root-dir");
    for findings in every_path(&root, None) {
        let files = findings
            .iter()
            .map(|finding| finding.file.as_str())
            .collect::<Vec<_>>();
        assert_eq!(files, vec!["tests/sample.test.mts"], "{findings:?}");
        assert_eq!(findings[0].target.as_deref(), Some("src/target.mts"));
    }
}

#[test]
fn unreadable_jest_root_dir_is_reported_and_never_guessed() {
    let root = runner_fixture("jest-root-dir-unreadable");
    for findings in every_path(&root, None) {
        // All findings: the config is unusable, so no test is checked against
        // a dropped setup and the only finding is the one on the config.
        assert_eq!(findings.len(), 1, "{findings:?}");
        let finding = &findings[0];
        assert_eq!(finding.file, "config/jest.config.cjs");
        assert_eq!(finding.line, 1);
        assert!(
            finding.message.contains("rootDir") && finding.message.contains("unanalyzable"),
            "{}",
            finding.message
        );
        assert_eq!(finding.target.as_deref(), Some("rootDir"));
    }
}

#[test]
fn unreadable_jest_root_dir_follows_the_unanalyzable_option() {
    let root = runner_fixture("jest-root-dir-unreadable");
    for findings in every_path(&root, Some(".no-mistakes-ignore.yml")) {
        assert!(findings.is_empty(), "{findings:?}");
    }
}

#[test]
fn vitest_only_selection_reports_no_jest_config() {
    let root = runner_fixture("jest-root-dir-unreadable");
    for findings in every_path(&root, Some(".no-mistakes-vitest-only.yml")) {
        assert!(
            findings
                .iter()
                .all(|finding| finding.file != "config/jest.config.cjs"),
            "{findings:?}"
        );
    }
}

#[test]
fn esm_dirname_and_path_join_read_root_dir() {
    let root = runner_fixture("jest-root-dir-esm");
    for findings in every_path(&root, None) {
        // `path.join(__dirname, "..")` over the ESM `__dirname` reads as the
        // fixture root: the test is checked, its setup mocks the external
        // import, and only the unmocked target is reported.
        let files = findings
            .iter()
            .map(|finding| finding.file.as_str())
            .collect::<Vec<_>>();
        assert_eq!(files, vec!["tests/sample.test.mts"], "{findings:?}");
        assert_eq!(findings[0].target.as_deref(), Some("src/target.mts"));
    }
}

#[test]
fn inline_project_without_root_dir_reads_from_the_config_folder() {
    let root = runner_fixture("jest-root-dir-inline");
    for findings in every_path(&root, None) {
        let files = findings
            .iter()
            .map(|finding| finding.file.as_str())
            .collect::<Vec<_>>();
        assert_eq!(files, vec!["config/unit/login.check.mts"], "{findings:?}");
    }
}

#[test]
fn json_root_dir_reads_and_broken_json_is_unreadable() {
    let root = runner_fixture("jest-root-dir-json");
    for findings in every_path(&root, None) {
        let test_findings = findings
            .iter()
            .filter(|finding| finding.file == "tests/login.check.mts")
            .count();
        assert_eq!(test_findings, 1, "{findings:?}");
        let config_findings = findings
            .iter()
            .filter(|finding| finding.file == "config/jest-broken.config.json")
            .collect::<Vec<_>>();
        assert_eq!(config_findings.len(), 1, "{findings:?}");
        assert!(
            config_findings[0].message.contains("unanalyzable"),
            "{}",
            config_findings[0].message
        );
        assert_eq!(findings.len(), 2, "{findings:?}");
    }
}

#[test]
fn unreadable_root_dir_is_reported_beside_listed_vitest_configs() {
    // Vitest configs are listed, so the Jest config is found by name. It is
    // the same config the rule reads, so its unreadable `rootDir` is reported
    // and its test is not checked without a message.
    let root = runner_fixture("jest-root-dir-beside-vitest");
    for findings in every_path(&root, None) {
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(findings[0].file, "jest.config.cjs");
        assert_eq!(findings[0].target.as_deref(), Some("rootDir"));
    }
}

#[test]
fn readable_root_dir_beside_listed_vitest_configs_checks_the_test() {
    let root = runner_fixture("jest-root-dir-beside-vitest-twin");
    for findings in every_path(&root, None) {
        let files = findings
            .iter()
            .map(|finding| finding.file.as_str())
            .collect::<Vec<_>>();
        assert_eq!(files, vec!["tests/login.check.mts"], "{findings:?}");
    }
}

#[test]
fn unreadable_root_dir_outside_the_rule_projects_is_not_reported() {
    // The rule is limited to the web project. The api config's tests are never
    // its to lose: the only in-scope file its patterns can name is already
    // checked through the readable web config, so no finding is noise.
    let root = runner_fixture("jest-root-dir-project-scope");
    for findings in every_path(&root, None) {
        assert!(
            findings
                .iter()
                .all(|finding| finding.file != "api/jest.config.cjs"),
            "{findings:?}"
        );
        let files = findings
            .iter()
            .map(|finding| finding.file.as_str())
            .collect::<Vec<_>>();
        assert_eq!(files, vec!["web/tests/login.check.mts"], "{findings:?}");
    }
}

#[test]
fn unreadable_root_dir_inside_the_rule_projects_is_reported() {
    let root = runner_fixture("jest-root-dir-project-in-scope");
    for findings in every_path(&root, None) {
        let files = findings
            .iter()
            .map(|finding| finding.file.as_str())
            .collect::<Vec<_>>();
        assert_eq!(files, vec!["web/jest.config.cjs"], "{findings:?}");
        assert_eq!(findings[0].target.as_deref(), Some("rootDir"));
    }
}
