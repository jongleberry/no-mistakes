use std::path::PathBuf;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-unmocked-dynamic-imports/fixture")
}

fn assert_configs(name: &str, cases: &[(&str, &str, &str)]) {
    let cases = cases
        .iter()
        .map(|(label, root, config)| {
            let root = fixtures().join(root);
            let config = root.join(config);
            (*label, root, config)
        })
        .collect::<Vec<_>>();
    crate::check_json_snapshot::assert_saved_fixture(name, &cases);
}

/// `Card.tsx` has no story and must be reported next to the scoped rule. The
/// scoped rule checks the test files of the project and no production file.
/// `include` replaces that selection; a second entry with it adds a file.
#[test]
fn check_json_snapshot_rule_scope_keeps_findings_of_other_rules() {
    assert_configs(
        "rule_scope_test_files",
        &[
            ("projects", "project-scope", ".no-mistakes.yml"),
            ("include-adds", "project-scope", "include-adds.yml"),
            ("include-replaces", "project-scope", "include-replaces.yml"),
        ],
    );
}

/// A computed Jest matcher follows `unanalyzable`, once for each config. Of
/// three entries that read one config, the one with `include` loses something
/// else, so there are two findings. A literal list, also in a constant or assigned to
/// the config, no matcher and a selection by runner project give no finding on it.
#[test]
fn check_json_snapshot_computed_jest_matcher_follows_unanalyzable() {
    assert_configs(
        "computed_jest_matcher",
        &[
            ("advise", "computed-matcher", "advise.yml"),
            ("ignore", "computed-matcher", "ignore.yml"),
            ("report", "computed-matcher", ".no-mistakes.yml"),
            (
                "selected-by-name",
                "computed-matcher",
                "selected-by-name.yml",
            ),
            ("assigned", "assigned-matcher", ".no-mistakes.yml"),
            ("constant", "constant-matcher", ".no-mistakes.yml"),
            ("project-inside", "computed-matcher", "project-inside.yml"),
            ("include", "computed-matcher", "include.yml"),
            (
                "include-with-setups",
                "computed-matcher-setup",
                ".no-mistakes.yml",
            ),
            (
                "several-entries",
                "computed-matcher-setup",
                "several-entries.yml",
            ),
            ("other-project", "other-project-matcher", ".no-mistakes.yml"),
            ("own-project", "other-project-matcher", "mobile.yml"),
            ("sibling-root-dir", "sibling-matcher", ".no-mistakes.yml"),
            ("computed-root-dir", "sibling-matcher", "computed-root.yml"),
            ("inline-root-dir", "sibling-matcher", "inline-root.yml"),
            ("later-inline", "sibling-matcher", "later-inline.yml"),
            ("literal-list", "literal-matcher", ".no-mistakes.yml"),
            ("no-matcher", "no-matcher", ".no-mistakes.yml"),
        ],
    );
}

/// `<rootDir>` follows `rootDir`: its tests are checked with the mocks of their setup
/// files. One that cannot be read is reported and never guessed, also for the config
/// of another project, since it can name any folder. So is a config that does not parse.
#[test]
fn check_json_snapshot_jest_root_dir_names_the_folder_of_the_matchers() {
    const CASES: &str =
        "../../../codebase-analysis/test-no-unmocked-dynamic-imports-runner-executions";
    let cases = [
        ("literal", "jest-root-dir", ".no-mistakes.yml"),
        ("esm", "jest-root-dir-esm", ".no-mistakes.yml"),
        ("inline", "jest-root-dir-inline", ".no-mistakes.yml"),
        ("json", "jest-root-dir-json", ".no-mistakes.yml"),
        (
            "beside-vitest",
            "jest-root-dir-beside-vitest-twin",
            ".no-mistakes.yml",
        ),
        ("unreadable", "jest-root-dir-unreadable", ".no-mistakes.yml"),
        (
            "unreadable-ignore",
            "jest-root-dir-unreadable",
            ".no-mistakes-ignore.yml",
        ),
        (
            "unreadable-vitest-only",
            "jest-root-dir-unreadable",
            ".no-mistakes-vitest-only.yml",
        ),
        (
            "unreadable-beside-vitest",
            "jest-root-dir-beside-vitest",
            ".no-mistakes.yml",
        ),
        (
            "unreadable-own-project",
            "jest-root-dir-project-in-scope",
            ".no-mistakes.yml",
        ),
        (
            "unreadable-other-project",
            "jest-root-dir-project-scope",
            ".no-mistakes.yml",
        ),
    ]
    .map(|(label, root, config)| (label, format!("{CASES}/{root}"), config));
    let cases = cases
        .iter()
        .map(|(label, root, config)| (*label, root.as_str(), *config))
        .collect::<Vec<_>>();
    assert_configs("jest_root_dir", &cases);
}

/// The spelling of a literal matcher does not matter: each of these names `login.check.ts`.
#[test]
fn check_json_snapshot_jest_matcher_spellings_name_their_tests() {
    assert_configs(
        "jest_matcher_spellings",
        &[
            ("quoted-key", "matcher-spellings", "quoted-key.yml"),
            ("comment", "matcher-spellings", "comment.yml"),
            ("parentheses", "matcher-spellings", "parentheses.yml"),
            (
                "quoted-regex-key",
                "matcher-spellings",
                "quoted-regex-key.yml",
            ),
        ],
    );
}
