use super::*;
use crate::codebase::rules::filesystem_dispatch::GITHUB_ACTIONS_NO_REQUIRED_PR_PATH_FILTERS;
use crate::codebase::rules::filesystem_dispatch::GITHUB_ACTIONS_PINNED_HASH;

#[test]
fn sourced_dispatch_reports_config_workflow_and_empty_file_findings() {
    for (rule, scenario, configuration, name, lines) in [
        (
            STRUCTURED_CONFIG_POLICY,
            "",
            "../configs/invalid-yaml.yml",
            "invalid.yml",
            vec![1],
        ),
        (
            GITHUB_ACTIONS_PINNED_HASH,
            "fail",
            ".no-mistakes.yml",
            ".github/workflows/ci.yml",
            vec![7, 9, 11, 13],
        ),
        (
            GITHUB_ACTIONS_NO_REQUIRED_PR_PATH_FILTERS,
            "",
            "../configs/aliased.yml",
            ".github/workflows/aliased.yml",
            vec![5],
        ),
        (
            NO_EMPTY_OR_COMMENTS_ONLY_FILES,
            "fail",
            ".no-mistakes.yml",
            "placeholder.ts",
            vec![1],
        ),
        (
            PACKAGE_JSON_WORKSPACE_COVERAGE,
            "../invalid-package-json",
            "../configs/require-named.yml",
            "packages/bad/package.json",
            vec![1, 2],
        ),
    ] {
        let root = crate::codebase::ts_resolver::normalize_path(
            &crate::test_support::rule_fixture_root(rule).join(scenario),
        );
        let config: NoMistakesConfig =
            serde_yaml::from_str(&std::fs::read_to_string(root.join(configuration)).unwrap())
                .unwrap();
        let files = [root.join(name)];
        assert!(files[0].is_file(), "{files:?}");
        let sources = crate::codebase::rules::source_store_for_files(&files);
        let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(&root);
        let findings = run(
            rule, &root, &config, &files, &sources, None, false, None, &snapshot,
        )
        .unwrap()
        .unwrap();
        assert!(
            findings
                .iter()
                .all(|finding| finding.rule == rule && finding.file == name),
            "{rule}: {findings:?}"
        );
        assert_eq!(
            findings
                .iter()
                .map(|finding| finding.line)
                .collect::<Vec<_>>(),
            lines,
            "{rule}: {findings:?}"
        );
    }
}
