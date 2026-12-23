//! Invalid configuration that `check` accepted before issue #8750.

use super::check_json_snapshot::rules_path;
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
            "naming-denied-token.yml",
            6,
            "options.deniedTokens[0].reason",
        ),
        ("live-scan-roots.yml", 5, "options.roots: invalid roots"),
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
            4,
            "glob root must be a non-empty",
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
fn invalid_runner_project_globs_stop_the_run() {
    for runner in ["bun", "jest", "node", "playwright", "swift", "vitest"] {
        let config = format!("{runner}-project-glob.yml");
        let detail = format!("tests.{runner}.projects.unit.include[0]: contains invalid glob");
        assert_rejected(&config, &[], 5, &detail);
    }
    let detail = "tests.vitest.projects.unit.exclude[1]: contains invalid glob";
    assert_rejected("vitest-project-exclude-glob.yml", &[], 6, detail);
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
