//! Invalid configuration stops `check` at load with exit 2 and no report, and
//! the error names the file, the line and the option. Valid twins still run.

use super::check_json_snapshot::rules_path;
use no_mistakes::config::v2::NoMistakesConfig;
use std::process::{Command, Output};

const DUPLICATE: &str = "only one of the values would apply";
const NO_TARGET: &str = "has no target, so it never runs";
const STORYBOOK: &str = "requires exactly one project target";
const TWINS: &str = "adviseNarrowerPartialTwins requires useSchemaCatalog";
const NO_VITEST_PROJECTS: &str = "requires at least one tests.vitest.projects entry";

fn check(config: &str, extra: &[&str]) -> Output {
    let root = rules_path("options-audit", "fixture", "issue-8750");
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--jobs", "1", "check", "--format", "json", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join(config))
        .args(extra)
        .output()
        .unwrap()
}

fn assert_rejected(config: &str, extra: &[&str], line: usize, detail: &str) {
    let out = check(config, extra);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(2), "{config}: {stderr}");
    assert!(out.stdout.is_empty(), "{config}: printed a partial report");
    assert!(stderr.contains(&format!("{config}:{line}:")), "{stderr}");
    assert!(stderr.contains(detail), "{config}: {stderr}");
}

#[test]
fn unknown_option_error_lists_shared_fields() {
    let out = check("shared-option-typo.yml", &[]);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(out.stdout.is_empty(), "printed a partial report");
    assert!(stderr.contains("shared-option-typo.yml:6:"), "{stderr}");
    assert!(stderr.contains("shared-option-typo.yml:10:"), "{stderr}");
    assert!(
        stderr.contains(
            "invalid options for rule `playwright-coverage` at options.unanalyzible: unknown field `unanalyzible`, expected `effort` or `unanalyzable`"
        ),
        "{stderr}"
    );
    let complexity = stderr
        .lines()
        .find(|line| line.contains("invalid options for rule `complexity` at options.unanalyzible"))
        .unwrap_or_else(|| panic!("{stderr}"));
    let fields = complexity
        .split_once("unknown field `unanalyzible`, expected one of ")
        .unwrap_or_else(|| panic!("{complexity}"))
        .1;
    for key in ["`max`", "`effort`", "`unanalyzable`"] {
        assert_eq!(fields.matches(key).count(), 1, "{complexity}");
    }
    for key in ["`scope`", "`projects`", "`tests`", "`severity`"] {
        assert!(!fields.contains(key), "{complexity}");
    }
    assert!(!stderr.contains("there are no fields"), "{stderr}");
}

#[test]
fn inventory_errors_omit_unsupported_policy() {
    let out = check("inventory-option-typo.yml", &[]);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    for rule in ["postgres-lock-inventory", "postgres-indexed-predicates"] {
        let diagnostic = stderr
            .lines()
            .find(|line| line.contains(rule))
            .unwrap_or_else(|| panic!("{stderr}"));
        assert!(
            diagnostic.contains("unknown field `unanalyzible`"),
            "{diagnostic}"
        );
        assert!(diagnostic.ends_with("`effort`"), "{diagnostic}");
        assert!(!diagnostic.contains("`unanalyzable`"), "{diagnostic}");
    }
}

#[test]
fn nested_kind_typo_names_the_unknown_key() {
    fn check_variants(rule: &str, line: usize, path: &str, files: &[&str]) {
        let detail = format!(
            "invalid options for rule `{rule}` at options.{path}.knid: unknown field `knid`, missing field `kind`"
        );
        for file in files {
            assert_rejected(&format!("{file}.yml"), &[], line, &detail);
        }
    }
    check_variants(
        "crap",
        5,
        "scope",
        &[
            "scope-kind",
            "unit-kind/scope-project",
            "unit-kind/scope-diff",
        ],
    );
    check_variants(
        "postgres-catalog-counts",
        7,
        "shapes[0].select",
        &[
            "select-kind",
            "unit-kind/select-tables",
            "unit-kind/select-triggers",
            "unit-kind/select-trigger-cross-table-write",
            "unit-kind/select-trigger-row-lock",
            "unit-kind/select-sql-unanalyzable",
            "unit-kind/select-indexes",
            "unit-kind/select-table-columns",
            "unit-kind/select-table-name",
            "unit-kind/select-column-name",
            "unit-kind/select-table-index-count",
        ],
    );
    check_variants(
        "postgres-bounded-statements",
        8,
        "columnBounds.tasks.owner_id.proof",
        &[
            "proof-kind",
            "unit-kind/proof-check",
            "unit-kind/proof-unique-index",
        ],
    );
}

#[test]
fn nested_kind_rejects_extra_fields_on_unit_variants() {
    assert_rejected(
        "unit-kind/scope-extra.yml",
        &[],
        5,
        "options.scope: unknown field `paths`",
    );
    assert_rejected(
        "unit-kind/select-extra.yml",
        &[],
        7,
        "options.shapes[0].select: unknown field `pattern`",
    );
}

#[test]
fn nested_kind_omission_keeps_the_original_message() {
    assert_rejected(
        "scope-base-kind.yml",
        &[],
        5,
        r#"invalid options for rule `crap` at options.scope: missing field `kind`. Supplied keys: ["base"]"#,
    );
    assert_rejected(
        "scope-missing-kind.yml",
        &[],
        5,
        r#"invalid options for rule `crap` at options.scope: missing field `kind`. Supplied keys: ["paths"]"#,
    );
}

#[test]
fn nested_kind_valid_options_load() {
    let root = rules_path("options-audit", "fixture", "issue-8750");
    for file in [
        "scope-valid-kind.yml",
        "select-valid-kind.yml",
        "proof-valid-kind.yml",
        "unit-kind/scope-valid.yml",
        "unit-kind/select-valid.yml",
    ] {
        let config =
            no_mistakes::config::v2::load_v2_config(&root, Some(&root.join(file))).unwrap();
        assert_eq!(config.rules.len(), 1);
    }
}

#[test]
fn unknown_nested_keys_stop_the_run() {
    for (config, line, detail) in [
        (
            "doc-banned-pattern.yml",
            5,
            "options.bannedPatterns[0].exclude",
        ),
        (
            "finite-domain.yml",
            6,
            "options.finiteDomainAssertions[0].module",
        ),
        (
            "generated-column.yml",
            7,
            "options.extraGeneratedColumns[0].source",
        ),
        (
            "naming-abbreviations.yml",
            6,
            "options.abbreviations.enable",
        ),
        (
            "exact-versions-unknown-nested.yml",
            7,
            "options.allowedPackages[0].package: unknown field `package`",
        ),
        (
            "naming-denied-token.yml",
            6,
            "options.deniedTokens[0].reason",
        ),
        (
            "live-scan-roots.yml",
            5,
            "options.roots[0].exclude: unknown field `exclude`",
        ),
        ("naming-plural.yml", 6, "options.plural.enabeld"),
        (
            "partition-exemption.yml",
            8,
            "options.partitionKeyExemptions[0].columns",
        ),
        ("react-traits.yml", 2, "reactTraits.assertNoFecth"),
        ("shape-allow.yml", 6, "options.allow[0].expires"),
        (
            "shape-banned-pattern.yml",
            6,
            "options.bannedTablePatterns[0].reason",
        ),
        ("trusted-sql-tag.yml", 6, "options.trustedSqlTags[0].alias"),
    ] {
        assert_rejected(config, &[], line, detail);
    }
}

#[test]
fn values_that_disable_an_assertion_stop_the_run() {
    for (config, line, detail) in [
        ("ci-paths-no-projects.yml", 5, NO_VITEST_PROJECTS),
        (
            "cycles-type.yml",
            5,
            "options.dependencyTypes[1]: unknown value `devDependency`",
        ),
        (
            "duplicate-bodies-no-include.yml",
            2,
            "test-no-duplicate-bodies requires a rule-level include",
        ),
        ("email-no-domains.yml", 4, "bannedDomains is required"),
        (
            "equals-no-value.yml",
            8,
            "options.policies[0].valueAssertions[0].value",
        ),
        (
            "equals-null-value.yml",
            8,
            "options.policies[0].valueAssertions[0].value",
        ),
        (
            "finite-kind.yml",
            6,
            "options.sets[0].kind: unknown value `ts-array-literals`",
        ),
        (
            "finite-left.yml",
            9,
            "options.comparisons[0].left: no set is named `aa`",
        ),
        (
            "finite-mode.yml",
            9,
            "options.comparisons[0].mode: unknown value `equal-sets`",
        ),
        ("finite-no-sets.yml", 6, "`options.sets` is empty"),
        (
            "finite-right.yml",
            9,
            "options.comparisons[0].right: no set is named `bb`",
        ),
        (
            "live-scan-empty-glob.yml",
            5,
            "rule `test-no-live-repository-scan` at options.roots[0].glob: glob root must be",
        ),
        ("mapping-no-projects.yml", 5, NO_VITEST_PROJECTS),
        (
            "redundant-runner.yml",
            5,
            "requires detectRepeatedDefinitions: true",
        ),
        ("redundant-twins.yml", 5, TWINS),
        ("skips-no-include.yml", 2, "requires a rule-level include"),
        ("skips-no-target.yml", 2, NO_TARGET),
        ("storybook-no-target.yml", 5, NO_TARGET),
        ("storybook-repository.yml", 5, STORYBOOK),
        ("storybook-two-projects.yml", 5, STORYBOOK),
    ] {
        assert_rejected(config, &[], line, detail);
    }
}

#[test]
fn exact_version_exceptions_are_validated_before_the_run() {
    for (config, detail) in [
        (
            "exact-versions-not-package.yml",
            "options.allowedPackages manifest `packages/app/manifest.json` must name a package.json file",
        ),
        (
            "exact-versions-duplicate-manifest.yml",
            "duplicates another entry after normalization",
        ),
        (
            "exact-versions-empty-exclude.yml",
            "options.excludePaths must not contain an empty pattern",
        ),
        (
            "exact-versions-empty-packages.yml",
            "must contain non-empty package names",
        ),
        (
            "exact-versions-invalid-glob.yml",
            "options.excludePaths",
        ),
    ] {
        assert_rejected(config, &[], 5, detail);
    }
}

#[test]
fn root_errors_name_the_configured_rule_and_option() {
    let scan = "test-no-live-repository-scan";
    let calls = "forbidden-calls";
    for (config, rule, line, detail) in [
        ("live-scan-root-forms.yml", scan, 5, "roots: each"),
        ("live-scan-root-forms.yml", scan, 11, "roots[1].glob:"),
        ("live-scan-root-forms.yml", scan, 16, "roots[0].vitest:"),
        ("live-scan-root-forms.yml", scan, 21, "roots[0].vitest:"),
        ("live-scan-root-forms.yml", scan, 26, "roots[0].playwright:"),
        ("live-scan-root-forms.yml", scan, 31, "roots[0].playwright:"),
        ("live-scan-root-forms.yml", scan, 37, "roots[0].callbackOf:"),
        ("live-scan-root-forms.yml", scan, 42, "excludeRoots:"),
        ("forbidden-calls-root-forms.yml", calls, 6, "roots[0].glob:"),
        (
            "forbidden-calls-root-forms.yml",
            calls,
            13,
            "roots[0].callbackOf.global:",
        ),
    ] {
        let detail =
            format!("{config}:{line}: invalid options for rule `{rule}` at options.{detail}");
        assert_rejected(config, &[], line, &detail);
    }
}

/// The runners come from the schema, so a new `projects` map needs a fixture here.
#[test]
fn invalid_globs_in_every_runner_project_map_stop_the_run() {
    let schema = serde_json::to_value(NoMistakesConfig::default().tests).unwrap();
    let runners: Vec<_> = schema
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, runner)| runner.get("projects").is_some())
        .map(|(name, _)| name.as_str())
        .collect();
    assert!(runners.contains(&"dotnet"), "{runners:?}");
    for runner in runners {
        let config = format!("{runner}-project-glob.yml");
        let line = if runner == "dotnet" { 6 } else { 5 };
        let detail = format!("tests.{runner}.projects.unit.include[0]: contains invalid glob");
        assert_rejected(&config, &[], line, &detail);
    }
    let detail = "tests.vitest.projects.unit.exclude[1]: contains invalid glob";
    assert_rejected("vitest-project-exclude-glob.yml", &[], 6, detail);
    let detail = "tests.dotnet.projects.unit.exclude[0]: contains invalid glob";
    assert_rejected("dotnet-project-exclude-glob.yml", &[], 7, detail);
}

#[test]
fn duplicate_jsonc_keys_stop_the_run() {
    assert_rejected("duplicate-top.jsonc", &[], 6, DUPLICATE);
    assert_rejected("duplicate-nested.jsonc", &[], 5, DUPLICATE);
    assert_rejected("duplicate-option.jsonc", &[], 7, DUPLICATE);
}

#[test]
fn an_unknown_set_kind_is_reported_at_low_effort_and_rejected_at_max() {
    let low = check("finite-kind-low.yml", &[]);
    assert_eq!(low.status.code(), Some(1));
    let max = ["--effort", "max"];
    let detail = "options.sets[0].kind: unknown value `ts-array-literals`";
    assert_rejected("finite-kind-low.yml", &max, 7, detail);
}

#[test]
fn valid_twins_still_run() {
    for (config, code) in [
        ("cycles-valid.yml", 0),
        ("doc-banned-pattern-valid.yml", 0),
        ("dotnet-project-valid.yml", 0),
        ("duplicate-bodies-valid.yml", 0),
        ("duplicate-valid.jsonc", 1),
        ("equals-false.yml", 0),
        ("equals-valid.yml", 1),
        ("finite-valid.yml", 1),
        ("live-scan-roots-valid.yml", 0),
        ("mapping-valid.yml", 0),
        ("react-traits-valid.yml", 0),
        ("vitest-coverage-sources-only.yml", 1),
        ("vitest-project-valid.yml", 0),
    ] {
        let out = check(config, &[]);
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(code), "{config}: {stderr}");
        assert!(!out.stdout.is_empty(), "{config}: {stderr}");
    }
}

#[test]
fn repository_shorthand_matches_explicit_rules_in_order() {
    use no_mistakes::config::v2::load_v2_config;
    let root = rules_path("options-audit", "fixture", "issue-8750").join("repository");
    let expected = load_v2_config(&root, Some(&root.join("explicit.yml"))).unwrap();
    let actual = load_v2_config(&root, None).unwrap();
    assert_eq!(expected.rules.len(), 2);
    assert_eq!(actual.rules, expected.rules);
}

#[test]
fn repository_shorthand_checks_ids_and_conflicting_keys() {
    for (file, message) in [
        ("unknown", "Did you mean `unique-exports`?"),
        ("scope", "without `rule` or `scope`"),
        ("rule", "without `rule` or `scope`"),
        ("invalid", "nonempty rule ID"),
        ("advisory", "advisory only"),
        ("typo", "unknown key `serverity`"),
    ] {
        assert_rejected(&format!("repository/{file}.yml"), &[], 2, message);
    }
}
