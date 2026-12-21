// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use std::path::PathBuf;
use std::process::Command;

fn run_plan_for(runner: Option<&str>, fixture: &str, changed_file: &str) -> serde_json::Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(fixture);
    let mut args = vec!["test", "plan"];
    if let Some(runner) = runner {
        args.push(runner);
    }
    args.extend([
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed_file,
        "--json",
    ]);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .output()
        .expect("no-mistakes should run");
    assert!(
        output.status.success(),
        "stderr: {}\nstdout: {}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout),
    );
    serde_json::from_slice(&output.stdout).expect("stdout should be valid JSON")
}

fn run_plan(fixture: &str, changed_file: &str) -> serde_json::Value {
    run_plan_for(Some("jest"), fixture, changed_file)
}

fn selected(plan: &serde_json::Value) -> Vec<String> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["test_file"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn jest_ordered_test_match_negation_excludes_fixtures_and_keeps_reincluded_test() {
    let plan = run_plan("jest-test-match-negation", "src/shared.js");
    assert_eq!(
        selected(&plan),
        vec!["src/app.test.js", "test-fixtures/keep.test.js"]
    );
    assert_eq!(plan["fallback_triggered"], false);
}

#[test]
fn jest_dynamic_test_match_keeps_wider_selection_and_warns() {
    let plan = run_plan("jest-test-match-dynamic-negation", "src/shared.js");
    assert_eq!(
        selected(&plan),
        vec!["src/app.test.js", "test-fixtures/maybe.test.js"]
    );
    assert_eq!(plan["fallback_triggered"], true);
    assert!(!plan["warnings"].as_array().unwrap().is_empty());
}

#[test]
fn jest_explicit_test_match_intersects_narrower_roots() {
    let plan = run_plan("jest-roots-intersection", "src/shared.ts");
    assert_eq!(selected(&plan), vec!["src/unit/keep.test.ts"]);
    assert_eq!(plan["fallback_triggered"], false);
}

#[test]
fn jest_module_name_mapper_replaces_ordinary_resolution_without_dropping_direct_tests() {
    // Editing the real module selects only the direct test, not the mapped test.
    let real_plan = run_plan("jest-mapper-replaces-ordinary", "src/real/util.ts");
    assert_eq!(selected(&real_plan), vec!["src/direct.test.ts"]);
    assert_eq!(real_plan["fallback_triggered"], false);

    // Editing the mock module selects only the mapped test.
    let mock_plan = run_plan("jest-mapper-replaces-ordinary", "src/mock/util.ts");
    assert_eq!(selected(&mock_plan), vec!["src/mapped.test.ts"]);
    assert_eq!(mock_plan["fallback_triggered"], false);
}

#[test]
fn jest_shared_setup_file_isolates_per_project_mapped_imports() {
    let alpha_plan = run_plan("jest-shared-setup-mapper", "packages/alpha/env/config.ts");
    assert_eq!(selected(&alpha_plan), vec!["packages/alpha/alpha.test.ts"]);

    let beta_plan = run_plan("jest-shared-setup-mapper", "packages/beta/env/config.ts");
    assert_eq!(selected(&beta_plan), vec!["packages/beta/beta.test.ts"]);

    // Unmapped project sharing the setup still keeps the ordinary tsconfig target.
    let gamma_plan = run_plan("jest-shared-setup-mapper", "packages/gamma/env/config.ts");
    assert_eq!(selected(&gamma_plan), vec!["packages/gamma/gamma.test.ts"]);

    // Counterexample: editing the shared setup or its unmapped import selects all projects.
    let common_plan = run_plan("jest-shared-setup-mapper", "shared/common.ts");
    assert_eq!(
        selected(&common_plan),
        vec![
            "packages/alpha/alpha.test.ts",
            "packages/beta/beta.test.ts",
            "packages/gamma/gamma.test.ts",
        ]
    );
}

#[test]
fn jest_json_setup_overrides_and_project_inheritance_select_only_active_setups() {
    // Overridden stale setup files and root-only setupFiles select nothing.
    assert!(selected(&run_plan(
        "jest-json-setup-overrides",
        "packages/one/stale-setup.js"
    ))
    .is_empty());
    assert!(selected(&run_plan(
        "jest-json-setup-overrides",
        "packages/two/stale-setup.js"
    ))
    .is_empty());
    assert!(selected(&run_plan("jest-json-setup-overrides", "root-only-setup.js")).is_empty());

    // Counterexamples: active setup, child globalSetup, and root globalSetup still select tests.
    assert_eq!(
        selected(&run_plan(
            "jest-json-setup-overrides",
            "packages/one/active-setup.js"
        )),
        vec!["packages/one/one.test.js"]
    );
    assert_eq!(
        selected(&run_plan(
            "jest-json-setup-overrides",
            "packages/two/two-global.js"
        )),
        vec!["packages/two/two.test.js"]
    );
    assert_eq!(
        selected(&run_plan("jest-json-setup-overrides", "root-global.js")),
        vec!["packages/one/one.test.js", "packages/two/two.test.js"]
    );
}

#[test]
fn jest_shared_alias_helper_keeps_ordinary_edge_for_unmapped_project() {
    // Project beta reaches helpers/h.ts only via ^@h$ and does not remap @env/*;
    // editing env/config.ts must still select beta, while alpha is isolated.
    assert_eq!(
        selected(&run_plan("jest-alias-helper-shared", "env/config.ts")),
        vec!["packages/beta/beta.test.ts"]
    );
    assert_eq!(
        selected(&run_plan(
            "jest-alias-helper-shared",
            "packages/alpha/env/config.ts"
        )),
        vec!["packages/alpha/alpha.test.ts"]
    );
    assert_eq!(
        selected(&run_plan("jest-alias-helper-shared", "helpers/h.ts")),
        vec![
            "packages/alpha/alpha.test.ts",
            "packages/beta/beta.test.ts",
        ]
    );
}

#[test]
fn jest_mapper_replaces_ordinary_edges_two_and_three_levels_deep() {
    assert_eq!(
        selected(&run_plan("jest-mapper-deep-helpers", "src/real/util.ts")),
        vec!["src/direct.test.ts"]
    );
    assert_eq!(
        selected(&run_plan("jest-mapper-deep-helpers", "src/mock/util.ts")),
        vec!["src/three-level.test.ts", "src/two-level.test.ts"]
    );
}

#[test]
fn jest_mapper_replaces_ordinary_edge_in_helper_reached_from_setup_file() {
    assert!(
        selected(&run_plan("jest-setup-helper-mapper", "src/real/util.ts")).is_empty()
    );
    assert_eq!(
        selected(&run_plan("jest-setup-helper-mapper", "src/mock/util.ts")),
        vec!["src/app.test.ts"]
    );
    assert_eq!(
        selected(&run_plan("jest-setup-helper-mapper", "setup/helper.ts")),
        vec!["src/app.test.ts"]
    );
}

#[test]
fn jest_mapper_replaces_ordinary_edge_through_import_cycle() {
    assert!(
        selected(&run_plan("jest-mapper-import-cycle", "src/real/util.ts")).is_empty()
    );
    assert_eq!(
        selected(&run_plan("jest-mapper-import-cycle", "src/mock/util.ts")),
        vec!["src/cycle.test.ts"]
    );
    assert_eq!(
        selected(&run_plan("jest-mapper-import-cycle", "src/cycle-b.ts")),
        vec!["src/cycle.test.ts"]
    );
}

#[test]
fn jest_repeated_spread_around_negation_keeps_reincluded_fixture_test() {
    let plan = run_plan("jest-test-match-repeated-spread", "src/shared.js");
    assert_eq!(
        selected(&plan),
        vec!["src/app.test.js", "test-fixtures/reinclude.test.js"]
    );
    assert_eq!(plan["fallback_triggered"], false);
}

#[test]
fn jest_mapper_replaces_edge_even_when_untested_app_imports_helper() {
    assert!(
        selected(&run_plan("jest-mapper-untested-app", "src/real/util.ts")).is_empty()
    );
    assert_eq!(
        selected(&run_plan("jest-mapper-untested-app", "src/mock/util.ts")),
        vec!["src/mapped.test.ts"]
    );
    assert_eq!(
        selected(&run_plan("jest-mapper-untested-app", "src/helper.ts")),
        vec!["src/mapped.test.ts"]
    );
}

#[test]
fn jest_mapper_suppression_keeps_vitest_test_reaching_same_helper() {
    assert!(selected(&run_plan(
        "jest-mapper-vitest-shared-helper",
        "src/real/util.ts"
    ))
    .is_empty());
    assert_eq!(
        selected(&run_plan_for(
            Some("vitest"),
            "jest-mapper-vitest-shared-helper",
            "src/real/util.ts"
        )),
        vec!["vitest-tests/real.test.ts"]
    );
    assert_eq!(
        selected(&run_plan_for(
            None,
            "jest-mapper-vitest-shared-helper",
            "src/real/util.ts"
        )),
        vec!["vitest-tests/real.test.ts"]
    );
    assert_eq!(
        selected(&run_plan_for(
            None,
            "jest-mapper-vitest-shared-helper",
            "src/mock/util.ts"
        )),
        vec!["jest-tests/mapped.test.ts"]
    );
}

#[test]
fn jest_mapper_suppression_keeps_plain_jest_project_without_mapper() {
    assert_eq!(
        selected(&run_plan(
            "jest-mapper-and-plain-project",
            "src/real/util.ts"
        )),
        vec!["packages/plain/plain.test.ts"]
    );
    assert_eq!(
        selected(&run_plan(
            "jest-mapper-and-plain-project",
            "src/mock/util.ts"
        )),
        vec!["packages/mapped/mapped.test.ts"]
    );
    assert_eq!(
        selected(&run_plan(
            "jest-mapper-and-plain-project",
            "src/helper.ts"
        )),
        vec![
            "packages/mapped/mapped.test.ts",
            "packages/plain/plain.test.ts",
        ]
    );
}
