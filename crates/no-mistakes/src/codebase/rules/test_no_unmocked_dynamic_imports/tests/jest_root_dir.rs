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
        let config_findings = findings
            .iter()
            .filter(|finding| finding.file == "config/jest.config.cjs")
            .collect::<Vec<_>>();
        assert_eq!(config_findings.len(), 1, "{findings:?}");
        let finding = config_findings[0];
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
        assert!(
            findings
                .iter()
                .all(|finding| finding.file != "config/jest.config.cjs"),
            "{findings:?}"
        );
    }
}
