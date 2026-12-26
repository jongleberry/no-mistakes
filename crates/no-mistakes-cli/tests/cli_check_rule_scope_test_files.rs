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
            (
                "conditional-jest-assignment",
                "jest-conditional-assignment-stories",
                ".no-mistakes.yml",
            ),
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

/// Without a found exported object, the folder of the config and the setup files in it
/// still apply, so only `other-lib` is reported. A config whose folder cannot be read is
/// reported, and never the import that one of its setup files mocks.
#[test]
fn check_json_snapshot_jest_setup_files_apply_or_their_config_is_reported() {
    assert_configs(
        "jest_config_setups",
        &[
            ("async-body", "jest-async-body", ".no-mistakes.yml"),
            ("merge-call", "jest-merge-call", ".no-mistakes.yml"),
            (
                "async-body-projects",
                "jest-async-body-projects",
                ".no-mistakes.yml",
            ),
            ("esm-filename", "jest-esm-filename", ".no-mistakes.yml"),
            ("import-meta", "jest-async-body", "import-meta.yml"),
            ("declared", "jest-async-body", "declared.yml"),
            ("root-dir", "jest-async-body", "root-dir.yml"),
            ("matcher", "jest-async-body", "matcher.yml"),
            ("local-base", "jest-async-body", "local-base.yml"),
            ("two-root-dirs", "jest-async-body", "two-root-dirs.yml"),
            ("cwd", "jest-async-body", "cwd.yml"),
            ("cwd-projects", "jest-async-body", "cwd-projects.yml"),
            ("cwd-include", "jest-async-body", "cwd-include.yml"),
        ],
    );
}

/// A setup file that can be read mocks `external-lib`, so only `other-lib` is reported.
/// With one that cannot be read, the config is reported and its tests are not judged.
#[test]
fn check_json_snapshot_jest_setup_forms_are_read_or_their_config_is_reported() {
    let configs = [
        "require-resolve",
        "path-join",
        "constant-spread",
        "next-spread",
        "next-projects",
        "own-spread",
        "member-spread",
        "conditional-spread",
        "filter",
        "url-dirname",
        "url-direct",
        "join-constant",
        "template",
        "assigned-root-dir",
        "partly-read-assigned",
        "unread-root-dir-roots",
        "ts-jest-root-dir",
        "base-folder",
        "roots-path-join",
        "roots-assigned",
        "roots-partly-read",
        "roots-computed-matcher",
        "inline-root-dir",
        "object-assign",
        "projects-assigned",
        "imported-base",
        "root-setup",
        "root-setup-glob",
        "nested-root-dir",
        "filter-ignore",
        "object-assign-root-dir",
        "extglob-matcher",
        "spread-nested-root-dir",
        "spread-root-dir",
        "merge-root-dir",
        "object-assign-override-root-dir",
    ]
    .map(|name| (name, format!("{name}.yml")));
    let mut cases = configs
        .iter()
        .map(|(name, config)| (*name, "jest-setup-forms", config.as_str()))
        .collect::<Vec<_>>();
    cases.push((
        "filter-disabled",
        "jest-filter-disabled",
        "filter-disabled.yml",
    ));
    cases.push((
        "negated-partly-read",
        "jest-negated-partly-read",
        ".no-mistakes.yml",
    ));
    cases.push((
        "unsupported-test-match",
        "jest-unsupported-test-match",
        ".no-mistakes.yml",
    ));
    cases.push((
        "negated-override",
        "jest-negated-override",
        ".no-mistakes.yml",
    ));
    assert_configs("jest_setup_forms", &cases);
}

/// Only a written matcher turns the default names off, so both packages are checked.
#[test]
fn check_json_snapshot_jest_config_without_matcher_keeps_the_default_names() {
    assert_configs(
        "jest_default_names",
        &[
            ("package-json", "jest-default-names", "package-json.yml"),
            ("unread-vitest", "jest-default-names", "unread-vitest.yml"),
            ("unread-project", "jest-default-names", "unread-project.yml"),
            (
                "next-to-matcher",
                "jest-default-names",
                "next-to-matcher.yml",
            ),
            ("next-to-vitest", "jest-default-names", "next-to-vitest.yml"),
            ("own-mocks", "jest-own-mocks", "partly-read.yml"),
        ],
    );
}

#[test]
fn asserted_vitest_include_keeps_default_names_out_of_the_rule() {
    assert_configs(
        "asserted_vitest_include",
        &[("asserted", "project-scope", "asserted.yml")],
    );
}
