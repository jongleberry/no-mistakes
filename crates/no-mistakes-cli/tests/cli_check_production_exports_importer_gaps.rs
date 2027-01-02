use std::path::PathBuf;
use std::process::Command;

const RULE: &str = "production-exports-only-used-by-tests";

fn root(case: &str) -> PathBuf {
    crate::check_json_snapshot::rules_path(RULE, "fixture", &format!("importer-gaps/{case}"))
}

fn report(case: &str) -> serde_json::Value {
    let root = root(case);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join(".no-mistakes.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    serde_json::from_slice(&output.stdout).unwrap()
}

/// Importer files carrying an advisory, in report order.
fn advised(case: &str) -> Vec<String> {
    report(case)["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["file"].as_str().unwrap().replace('\\', "/"))
        .collect()
}

fn targets(case: &str) -> Vec<String> {
    report(case)["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["target"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn accepted_shapes_keep_the_definite_finding_and_drop_the_advisory() {
    for case in [
        "ambient-modules",
        "asset-imports",
        "picked-type-imports",
        "mock-type-assertions",
        "commonjs-exports",
    ] {
        assert!(advised(case).is_empty(), "{case}: {}", report(case));
    }
    for case in ["ambient-modules", "asset-imports", "commonjs-exports"] {
        assert_eq!(targets(case), ["value"], "{case}");
    }
}

#[test]
fn created_require_is_an_ordinary_require_selector() {
    assert!(advised("create-require").is_empty());
    assert_eq!(targets("create-require"), ["value"]);
    assert!(advised("literal-require").is_empty());
    assert_eq!(targets("literal-require"), ["rules", "value"]);
}

#[test]
fn require_calls_keep_receiver_uncertainty_and_safe_siblings() {
    assert_eq!(targets("require-receivers"), ["safeSibling"]);
    assert_eq!(
        advised("require-receivers"),
        ["src/consumer.cjs", "src/consumer.cjs"]
    );
}

#[test]
fn require_consumes_resolved_star_exports() {
    assert_eq!(targets("require-stars"), ["sibling"]);
    assert!(advised("require-stars").is_empty());
}

#[test]
fn bound_and_inline_created_requires_select_their_properties() {
    assert_eq!(targets("created-require-forms"), ["bound", "inline"]);
    assert!(advised("created-require-forms").is_empty());
}

#[test]
fn near_misses_keep_their_advisories() {
    for (case, files) in [
        (
            "ambient-modules-near-miss",
            vec![
                "src/body-export-all.d.ts",
                "src/body-export-from.d.ts",
                // The import-equals form is also its own unsupported form.
                "src/body-import-equals.d.ts",
                "src/body-import-equals.d.ts",
                "src/body-import.d.ts",
            ],
        ),
        (
            "asset-imports-near-miss",
            vec![
                "src/code.mts",
                "src/directory.mts",
                "src/missing.mts",
                "src/query.mts",
            ],
        ),
        (
            "picked-type-imports-near-miss",
            vec![
                "tests/absent-key.test.mts",
                "tests/bare.test.mts",
                "tests/computed-key.test.mts",
                "tests/local-pick.test.mts",
                "tests/mixed-union.test.mts",
                "tests/numeric-key.test.mts",
                "tests/omit.test.mts",
                "tests/other-generic.test.mts",
                "tests/qualified-pick.test.mts",
            ],
        ),
        (
            "mock-type-assertions-near-miss",
            vec![
                "tests/callback.test.mts",
                "tests/local-vi.test.mts",
                "tests/member-callee.test.mts",
                "tests/not-a-factory.test.mts",
                "tests/not-a-mock.test.mts",
                "tests/other-module.test.mts",
                "tests/plain-assertion.test.mts",
                "tests/wrong-callee.test.mts",
            ],
        ),
        (
            "commonjs-exports-near-miss",
            vec![
                "src/alias.cjs",
                "src/chained.cjs",
                "src/compound.cjs",
                "src/computed.cjs",
                "src/mixed.cjs",
                "src/mixed.cjs",
                "src/mutated.cjs",
                "src/nested.cjs",
                "src/optional.cjs",
                "src/rhs.cjs",
                "src/twice.cjs",
                "src/twice.cjs",
                "src/whole.cjs",
            ],
        ),
        (
            "create-require-near-miss",
            vec![
                "tests/alias.test.mts",
                "tests/alias.test.mts",
                "tests/computed.test.mts",
                "tests/computed.test.mts",
                "tests/destructured.test.mts",
                "tests/escape-alias.test.mts",
                "tests/escape-argument.test.mts",
                "tests/escape-call.test.mts",
                "tests/escape-comma.test.mts",
                "tests/escape-export-const.test.mts",
                "tests/escape-export-default.test.mts",
                "tests/escape-map.test.mts",
                "tests/no-base.test.mts",
                "tests/other-base.test.mts",
                "tests/reassigned.test.mts",
                "tests/unknown-source.test.mts",
            ],
        ),
    ] {
        assert_eq!(advised(case), files, "{case}: {}", report(case));
    }
}

#[test]
fn importer_gaps_check_json_snapshot() {
    let cases: Vec<_> = [
        "ambient-modules",
        "ambient-modules-near-miss",
        "asset-imports",
        "asset-imports-near-miss",
        "picked-type-imports",
        "picked-type-imports-near-miss",
        "mock-type-assertions",
        "mock-type-assertions-near-miss",
        "commonjs-exports",
        "commonjs-exports-near-miss",
        "create-require",
        "literal-require",
        "require-receivers",
        "require-stars",
        "created-require-forms",
        "create-require-near-miss",
    ]
    .into_iter()
    .map(|case| (case, root(case), root(case).join(".no-mistakes.yml")))
    .collect();
    crate::check_json_snapshot::assert_saved_fixture("production_exports_importer_gaps", &cases);
}

#[test]
fn proof_cases_mock_hoisted_and_computed_test_import() {
    let hoisted = crate::check_json_snapshot::rules_path(RULE, "fixture", "mock-hoisted");
    let hoisted_proven =
        crate::check_json_snapshot::rules_path(RULE, "fixture", "mock-hoisted-proven");
    let computed = root("computed-test-import");
    let cases = [
        (
            "mock_hoisted",
            hoisted.clone(),
            hoisted.join(".no-mistakes.yml"),
        ),
        (
            "mock_hoisted_proven",
            hoisted_proven.clone(),
            hoisted_proven.join(".no-mistakes.yml"),
        ),
        (
            "computed_test_import",
            computed.clone(),
            computed.join(".no-mistakes.yml"),
        ),
    ];
    crate::check_json_snapshot::assert_saved_fixture(
        "production_exports_mock_hoisted_and_computed",
        &cases,
    );
}

#[test]
fn proof_cases_test_loads() {
    let root = root("test-loads");
    let cases = [".no-mistakes.yml", "generated.yml", "invalid.yml"]
        .map(|config| (config, root.clone(), root.join(config)));
    crate::check_json_snapshot::assert_saved_fixture("test_loads", &cases);
}

#[test]
fn advisory_proof_selected_graph() {
    let fixture = root("selected-graph");
    let cases = [(
        "selected",
        fixture.clone(),
        fixture.join(".no-mistakes.yml"),
    )];
    let selected = crate::check_json_snapshot::assert_saved_fixture_report(
        "production_exports_selected_graph",
        &cases,
        &[],
        &["--only", RULE, "--timeout", "0"],
    );
    let full = crate::check_json_snapshot::assert_saved_fixture_report(
        "production_exports_full_graph",
        &cases,
        &[],
        &["--timeout", "0"],
    );
    for key in ["advisories", "rules"] {
        assert_eq!(
            selected["selected"]["report"][key], full["selected"]["report"][key],
            "{key}"
        );
    }
}

#[test]
fn advisory_proof_project_importers() {
    let walk = crate::saved_fixture::materialize_path(&root("walk"));
    let cases = [
        ("external", root("outside/app")),
        ("outside_git", walk.path().join("app")),
    ]
    .map(|(name, path)| (name, path.clone(), path.join(".no-mistakes.yml")));
    let run = |name, args: &[&str]| {
        crate::check_json_snapshot::assert_saved_fixture_report(name, &cases, &[], args)
    };
    let full = run("production_exports_projects_full", &["--timeout", "0"]);
    let selected = run(
        "production_exports_projects_only",
        &["--only", RULE, "--timeout", "0"],
    );
    for (name, _, _) in cases {
        let findings = &full[name]["report"]["rules"];
        assert_eq!(findings.as_array().unwrap().len(), 1);
        assert_eq!(findings[0]["target"], "paint");
        for key in ["rules", "advisories"] {
            assert_eq!(
                selected[name]["report"][key], full[name]["report"][key],
                "{name}"
            );
        }
    }
}
