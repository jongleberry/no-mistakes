use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use std::path::PathBuf;

const RULE: &str = "config-path-references";

fn root(kind: &str, name: &str) -> PathBuf {
    rules_path(RULE, kind, name)
}

fn config(name: &str) -> PathBuf {
    rules_path(RULE, "configs", name)
}

#[test]
fn config_path_references_json_matches_snapshot() {
    // Former check_with_files output whose file list is what CLI discovery
    // returns for that directory. Preset configs keep the projects, tests, and
    // testPlan sections the no-mistakes preset reads from the loaded config.
    // Knip fixtures under a `fixtures` directory stay in the unit tests.
    let fixture = root(".", "fixture");
    assert_saved_fixture(
        "config_path_references",
        &[
            (
                "missing_literal",
                fixture.clone(),
                config("missing-literal.yml"),
            ),
            (
                "glob_outside_include",
                fixture.clone(),
                config("glob-outside-include.yml"),
            ),
            ("invalid_yaml", fixture, config("unreadable-config.yml")),
            (
                "presets_fail",
                root(".", "presets-fail"),
                config("presets-fail.yml"),
            ),
            (
                "presets_pass",
                root(".", "presets-pass"),
                config("presets-pass.yml"),
            ),
            (
                "invalid_sgconfig",
                root("fixture", "cases/invalid-sgconfig"),
                config("sgconfig.yml"),
            ),
            (
                "disable_file",
                root("suppression", "disable-file"),
                config("sgconfig.yml"),
            ),
            (
                "disable_line",
                root("suppression", "disable-line"),
                config("sgconfig.yml"),
            ),
            // The preset anchors missing paths at line 1, above the directive target.
            (
                "first_line_next_line_directive",
                root("suppression", "disable-next-line"),
                config("sgconfig.yml"),
            ),
            (
                "pnpm_invalid_yaml",
                root("fixture", "cases/pnpm-filter-invalid-yaml"),
                config("pnpm-invalid-yaml.yml"),
            ),
            // The finding of the other rule stays when this rule fails.
            (
                "pnpm_bad_glob_beside_another_rule",
                root("fixture", "cases/pnpm-filter-bad-glob"),
                config("pnpm-bad-glob-beside-timeouts.yml"),
            ),
            // `existing.yml` holds clean twins for the valid forms in `missing.yml`
            // (unbraced `./apps/web[origin/main]` and root `./*-service` have none).
            // `unread.yml` holds what cannot be judged.
            (
                "pnpm_selectors",
                root(".", "pnpm-selectors"),
                root("pnpm-selectors", ".no-mistakes.yml"),
            ),
            (
                "pnpm_selectors_report",
                root(".", "pnpm-selectors"),
                config("pnpm-selectors-report.yml"),
            ),
            (
                "pnpm_selectors_ignore",
                root(".", "pnpm-selectors"),
                config("pnpm-selectors-ignore.yml"),
            ),
            (
                "pnpm_selector_expression",
                root(".", "pnpm-selector-expression"),
                root("pnpm-selector-expression", ".no-mistakes.yml"),
            ),
            // A folder-only glob still fails outside pnpm selectors.
            (
                "folder_only_glob_outside_pnpm",
                root(".", "folder-only-glob"),
                root("folder-only-glob", ".no-mistakes.yml"),
            ),
        ],
    );
}
