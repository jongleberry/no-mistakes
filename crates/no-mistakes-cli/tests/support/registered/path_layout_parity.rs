use crate::registration::quality::path_layout;
use crate::{codebase, config, test_support};
use anyhow::Result;
use codebase::rules::{run_filesystem_rules, RuleFinding};
use config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

type Standalone = fn(&Path, &NoMistakesConfig) -> Result<Vec<RuleFinding>>;
type Prepared = fn(&Path, &NoMistakesConfig, &[PathBuf]) -> Result<Vec<RuleFinding>>;

#[test]
fn filesystem_entrypoints_match_prepared_inventory_on_saved_positive_and_negative_cases() {
    let cases: &[(&str, &str, &str, bool, Standalone, Prepared)] = &[
        (
            "file-extension-policy",
            "pass",
            "backend-ts.yml",
            false,
            codebase::rules::file_extension_policy::check,
            |root, config, files| {
                let sources = codebase::rules::source_store_for_files(files);
                path_layout::file_extension_policy::check_with_files_and_sources(
                    root, config, files, &sources,
                )
            },
        ),
        (
            "file-extension-policy",
            "fail",
            "backend-js.yml",
            true,
            codebase::rules::file_extension_policy::check,
            |root, config, files| {
                let sources = codebase::rules::source_store_for_files(files);
                path_layout::file_extension_policy::check_with_files_and_sources(
                    root, config, files, &sources,
                )
            },
        ),
        (
            "banned-renamed-files",
            "pass",
            "middleware-web.yml",
            false,
            codebase::rules::banned_renamed_files::check,
            path_layout::banned_renamed_files::check_with_files,
        ),
        (
            "banned-renamed-files",
            "fail",
            "middleware-web.yml",
            true,
            codebase::rules::banned_renamed_files::check,
            path_layout::banned_renamed_files::check_with_files,
        ),
        (
            "require-test-per-subdir",
            "email-with-test",
            "agents-test-mts.yml",
            false,
            codebase::rules::require_test_per_subdir::check,
            path_layout::require_test_per_subdir::check_with_files,
        ),
        (
            "require-test-per-subdir",
            "email-source-only",
            "agents-test-mts.yml",
            true,
            codebase::rules::require_test_per_subdir::check,
            path_layout::require_test_per_subdir::check_with_files,
        ),
        (
            "require-files-in-subdirs",
            "pass",
            "queues-required.yml",
            false,
            codebase::rules::require_files_in_subdirs::check,
            path_layout::require_files_in_subdirs::check_with_files,
        ),
        (
            "require-files-in-subdirs",
            "fail",
            "queues-required.yml",
            true,
            codebase::rules::require_files_in_subdirs::check,
            path_layout::require_files_in_subdirs::check_with_files,
        ),
    ];
    for &(rule, fixture, config_file, fails, standalone, prepared) in cases {
        let fixtures = test_support::rule_fixture_root(rule);
        let root = codebase::ts_resolver::normalize_path(&fixtures.join(fixture));
        let config = config::v2::load_v2_config(
            &root,
            Some(&fixtures.parent().unwrap().join("configs").join(config_file)),
        )
        .unwrap();
        let files = codebase::ts_source::discover_files(&root, &config.filesystem.skip_directories);
        assert!(!files.is_empty(), "{rule}/{fixture} inventory");
        let actual = standalone(&root, &config).unwrap();
        assert_eq!(!actual.is_empty(), fails, "{rule}/{fixture}: {actual:?}");
        let expected = prepared(&root, &config, &files).unwrap();
        assert_eq!(
            serde_json::to_value(&actual).unwrap(),
            serde_json::to_value(expected).unwrap(),
            "{rule}/{fixture}"
        );
    }
}

#[test]
fn run_filesystem_rules_applies_shared_suppression() {
    let root = codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/banned-renamed-files/fixture/fail"),
    );
    let findings = run_filesystem_rules(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    assert_eq!(
        findings
            .iter()
            .map(|finding| finding.file.as_str())
            .collect::<Vec<_>>(),
        vec!["web/middleware.ts", "web/next-line/middleware.ts"]
    );
}

#[test]
fn standalone_filesystem_rules_preserve_option_roots_without_leaking() {
    let root =
        codebase::ts_resolver::normalize_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/rules/filesystem-dispatch/option-root-under-skipped-dir/fixture",
        ));
    let config = root.join(".no-mistakes.yml");

    let findings = run_filesystem_rules(&root, Some(&config)).unwrap();

    let pairs: Vec<(&str, &str)> = findings
        .iter()
        .map(|finding| (finding.rule.as_str(), finding.file.as_str()))
        .collect();
    assert_eq!(
        pairs,
        vec![(
            codebase::rules::RUST_NO_INLINE_TESTS,
            "fixtures/app/src/lib.rs"
        )],
        "{findings:#?}"
    );
}
