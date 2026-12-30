// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use std::path::PathBuf;
use std::process::Command;

fn run_plan(fixture: &str, changed_file: &str) -> serde_json::Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(fixture);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "test",
            "plan", "jest",
            "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            changed_file,
            "--json",
        ])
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
        vec![
            "src/app.test.js",
            "src/shared.js",
            "test-fixtures/maybe.test.js"
        ]
    );
    assert_eq!(plan["fallback_triggered"], true);
    assert!(!plan["warnings"].as_array().unwrap().is_empty());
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
fn jest_explicit_test_match_intersects_narrower_roots() {
    let plan = run_plan("jest-roots-intersection", "src/shared.ts");
    assert_eq!(selected(&plan), vec!["src/unit/keep.test.ts"]);
    assert_eq!(plan["fallback_triggered"], false);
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
fn jest_star_negation_does_not_cross_directory_separator() {
    let plan = run_plan("jest-test-match-star-negation", "src/shared.js");
    assert_eq!(selected(&plan), vec!["e2e/nested/deep.test.js"]);
    assert_eq!(plan["fallback_triggered"], false);
}

#[test]
fn jest_relative_negation_keeps_tests_jest_runs() {
    let plan = run_plan("jest-test-match-relative-negation", "src/shared.js");
    assert_eq!(selected(&plan), vec!["test-fixtures/keep.test.js"]);
}

#[test]
fn jest_extglob_reinclude_after_negation_keeps_tests_jest_runs() {
    let plan = run_plan("jest-test-match-extglob-reinclude", "src/shared.js");
    assert_eq!(
        selected(&plan),
        vec!["src/shared.js", "test-fixtures/keep.test.js"]
    );
}

#[test]
fn jest_narrowed_roots_reinclude_naming_root_directory_keeps_test() {
    let plan = run_plan("jest-test-match-roots-reinclude", "src/shared.js");
    assert_eq!(selected(&plan), vec!["src/sub/keep.test.js"]);
    assert_eq!(plan["fallback_triggered"], false);
}

#[test]
fn jest_default_extglob_test_match_selects_matching_tests_without_warning() {
    let plan = run_plan("jest-test-match-extglob-default", "src/shared.js");
    assert_eq!(
        selected(&plan),
        vec!["src/app.spec.js", "src/util.test.tsx"]
    );
    assert_eq!(plan["fallback_triggered"], false);
    assert!(plan["warnings"].as_array().unwrap().is_empty());
}

#[test]
fn jest_unsupported_extglob_widens_to_roots_with_warning() {
    let plan = run_plan("jest-test-match-extglob-unsupported", "src/shared.js");
    assert_eq!(selected(&plan), vec!["src/app.test.js", "src/shared.js"]);
    assert!(!plan["warnings"].as_array().unwrap().is_empty());
}

#[test]
fn jest_dynamic_positive_test_match_widens_to_roots_and_keeps_spec_file() {
    let plan = run_plan("jest-test-match-dynamic-positive", "src/shared.js");
    assert_eq!(
        selected(&plan),
        vec!["src/app.test.js", "src/feature.spec.js", "src/shared.js"]
    );
    assert_eq!(plan["fallback_triggered"], true);
    assert!(!plan["warnings"].as_array().unwrap().is_empty());
}

#[test]
fn jest_dynamic_regex_keeps_all_candidates_in_roots() {
    for fixture in ["jest-regex-spread", "jest-regex-call"] {
        let plan = run_plan(fixture, "src/shared.js");
        assert_eq!(
            selected(&plan),
            vec!["src/app.test.js", "src/feature.spec.js", "src/shared.js"]
        );
        assert_eq!(plan["fallback_triggered"], true);
        assert!(!plan["warnings"].as_array().unwrap().is_empty());
    }
    let plan = run_plan("jest-regex-static", "src/shared.js");
    assert_eq!(selected(&plan), vec!["src/app.test.js"]);
    assert_eq!(plan["fallback_triggered"], false);
}

#[test]
fn jest_assigned_test_match_selects_its_test() {
    let plan = run_plan("jest-test-match-assigned", "src/login.check.js");
    assert_eq!(selected(&plan), vec!["src/login.check.js"]);
    assert_eq!(plan["fallback_triggered"], false);
}

#[test]
fn jest_test_match_assigned_in_a_condition_widens_and_warns() {
    let plan = run_plan(
        "jest-test-match-assigned-in-condition",
        "src/login.check.js",
    );
    assert_eq!(selected(&plan), vec!["src/login.check.js"]);
    assert_eq!(plan["fallback_triggered"], true);
    assert_eq!(plan["warnings"][0]["file"], "jest.config.js");
    assert_eq!(plan["warnings"][0]["line"], 4);
}

/// The files of the plan are all below `rootDir`, so a test must not be lost.
#[test]
fn jest_root_dir_above_the_analyzed_root_selects_the_tests_below_it() {
    let plan = run_plan("jest-root-dir-above/default", "src/login.test.js");
    assert_eq!(selected(&plan), vec!["src/login.test.js"]);
    assert_eq!(plan["fallback_triggered"], false);

    let plan = run_plan("jest-root-dir-above/anchored", "src/login.check.js");
    assert_eq!(selected(&plan), vec!["src/login.check.js"]);
    let plan = run_plan("jest-root-dir-above/anchored", "src/login.test.js");
    assert!(selected(&plan).is_empty());
}

/// What cannot be read next to a config takes nothing from what can be read in it.
#[test]
fn jest_partly_read_configs_keep_their_tests() {
    for (fixture, changed, expected) in [
        ("coverage-call", "src/login.js", "test/login.test.js"),
        ("merge-call", "src/login.js", "test/login.test.js"),
        ("projects-call", "packages/a/setup.js", "packages/a/a.check.js"),
        ("mapped-projects", "jest.setup.js", "test/login.test.js"),
        ("next-two-roots", "api/orders.js", "api/orders.test.js"),
        ("assigned-root-dir", "jest.setup.js", "test/login.test.js"),
    ] {
        let plan = run_plan(&format!("jest-partly-read/{fixture}"), changed);
        assert_eq!(selected(&plan), vec![expected], "{fixture}");
    }
}

/// `__dirname` in a base config is the folder of that file, and the options of the whole
/// file, which only rules use, give a plan no warning.
#[test]
fn jest_base_folder_and_merged_config_select_without_a_fallback() {
    for fixture in ["base-folder", "merge-assigned"] {
        let plan = run_plan(&format!("jest-partly-read/{fixture}"), "src/login.js");
        assert_eq!(selected(&plan), vec!["src/login.check.js"], "{fixture}");
        assert_eq!(plan["fallback_triggered"], false, "{fixture}");
    }
}

#[test]
fn assigned_mapper_selects_alias_importer() {
    let plan = run_plan("jest-assigned-mapper", "src/login.js");
    assert_eq!(plan["selected_tests"][0]["test_file"], "login.test.js", "{plan}");
}

#[test]
fn jest_object_assign_tracks_setup_files_and_required_base_config() {
    for changed in ["setup/env.js", "setup/after.js", "jest.config.base.cjs"] {
        let plan = run_plan("jest-object-assign", changed);
        assert_eq!(selected(&plan), vec!["src/sum.test.js"], "{changed}: {plan}");
        assert_eq!(plan["fallback_triggered"], false, "{changed}: {plan}");
    }
    let base_plan = run_plan("jest-object-assign", "jest.config.base.cjs");
    assert_eq!(
        base_plan["selected_tests"][0]["reasons"][0]["via"],
        serde_json::json!(["runner-config"])
    );
}

#[test]
fn jest_object_assign_base_keeps_mapper_and_later_assignments() {
    for changed in ["src/math.js", "setup/after.js", "setup/env.js", "jest.base.cjs"] {
        let plan = run_plan("jest-object-assign-base", changed);
        assert_eq!(selected(&plan), vec!["src/math.test.js"], "{changed}: {plan}");
    }
    let base_plan = run_plan("jest-object-assign-base", "jest.base.cjs");
    assert_eq!(
        base_plan["selected_tests"][0]["reasons"][0]["via"],
        serde_json::json!(["runner-config"])
    );
}

#[test]
fn jest_object_assign_projects_tracks_listing_base_config() {
    let plan = run_plan("jest-object-assign-projects", "jest.base.cjs");
    assert_eq!(
        selected(&plan),
        vec!["inline/a.test.js", "pkg/b.test.js"],
        "{plan}"
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    let list_plan = run_plan("jest-object-assign-projects", "jest.config.cjs");
    assert_eq!(
        selected(&list_plan),
        vec!["inline/a.test.js", "pkg/b.test.js"],
        "{list_plan}"
    );
}

#[test]
fn jest_require_json_base_reads_options_and_tracks_file() {
    for changed in ["setup/env.js", "setup/after.js", "jest.base.json"] {
        let plan = run_plan("jest-require-json-base", changed);
        assert_eq!(selected(&plan), vec!["src/a.test.js"], "{changed}: {plan}");
    }
    let base_plan = run_plan("jest-require-json-base", "jest.base.json");
    assert_eq!(
        base_plan["selected_tests"][0]["reasons"][0]["via"],
        serde_json::json!(["runner-config"])
    );
}

#[test]
fn jest_required_factory_follows_returned_object_assign() {
    for changed in ["setup/env.js", "setup/after.js", "jest.base.cjs"] {
        let plan = run_plan("jest-required-factory", changed);
        assert_eq!(selected(&plan), vec!["src/a.test.js"], "{changed}: {plan}");
    }
    let base_plan = run_plan("jest-required-factory", "jest.base.cjs");
    assert_eq!(
        base_plan["selected_tests"][0]["reasons"][0]["via"],
        serde_json::json!(["runner-config"])
    );
}

#[test]
fn jest_required_factory_unread_warns_and_keeps_caller_options() {
    let plan = run_plan("jest-required-factory-unread", "setup/after.js");
    assert_eq!(selected(&plan), vec!["src/a.test.js"], "{plan}");
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    assert!(!plan["warnings"].as_array().unwrap().is_empty(), "{plan}");

    let base_plan = run_plan("jest-required-factory-unread", "jest.base.cjs");
    assert_eq!(selected(&base_plan), vec!["src/a.test.js"], "{base_plan}");
}

#[test]
fn jest_imported_factory_spread_tracks_factory_and_setups() {
    for changed in ["setup.js", "setup/base.js", "jest.factory.js"] {
        let plan = run_plan("jest-imported-factory-spread", changed);
        assert_eq!(selected(&plan), vec!["src/app.test.js"], "{changed}: {plan}");
        assert!(
            plan["warnings"].as_array().unwrap().is_empty(),
            "{changed}: {plan}"
        );
    }
    let factory_plan = run_plan("jest-imported-factory-spread", "jest.factory.js");
    assert_eq!(
        factory_plan["selected_tests"][0]["reasons"][0]["via"],
        serde_json::json!(["runner-config"])
    );
}

#[test]
fn jest_imported_factory_reexport_tracks_barrel_factory_and_base() {
    for changed in [
        "setup/after.js",
        "setup/base.js",
        "base.mjs",
        "factory.mjs",
        "barrel.mjs",
    ] {
        let plan = run_plan("jest-imported-factory-reexport", changed);
        assert_eq!(selected(&plan), vec!["src/app.test.js"], "{changed}: {plan}");
        assert!(
            plan["warnings"].as_array().unwrap().is_empty(),
            "{changed}: {plan}"
        );
    }
}

#[test]
fn jest_imported_factory_projects_scopes_setups_and_shares_factory() {
    assert_eq!(
        selected(&run_plan(
            "jest-imported-factory-projects",
            "packages/a/setup.js"
        )),
        vec!["packages/a/a.test.js"]
    );
    assert_eq!(
        selected(&run_plan(
            "jest-imported-factory-projects",
            "packages/b/setup.js"
        )),
        vec!["packages/b/b.test.js"]
    );
    for shared in ["jest.factory.cjs", "setup/shared.js"] {
        let plan = run_plan("jest-imported-factory-projects", shared);
        assert_eq!(
            selected(&plan),
            vec!["packages/a/a.test.js", "packages/b/b.test.js"],
            "{shared}: {plan}"
        );
        assert!(
            plan["warnings"].as_array().unwrap().is_empty(),
            "{shared}: {plan}"
        );
    }
}

#[test]
fn jest_imported_factory_setup_stmts_warns_and_keeps_caller_files() {
    for changed in ["setup.js", "jest.factory.cjs"] {
        let plan = run_plan("jest-imported-factory-setup-stmts", changed);
        assert_eq!(selected(&plan), vec!["src/app.test.js"], "{changed}: {plan}");
        assert_eq!(plan["fallback_triggered"], true, "{changed}: {plan}");
        assert!(
            !plan["warnings"].as_array().unwrap().is_empty(),
            "{changed}: {plan}"
        );
    }
}

#[test]
fn jest_factory_shadowed_param_reads_caller_argument() {
    for changed in ["setup/caller.js", "jest.factory.cjs"] {
        let plan = run_plan("jest-factory-shadowed-param", changed);
        assert_eq!(selected(&plan), vec!["src/app.test.js"], "{changed}: {plan}");
        assert!(
            plan["warnings"].as_array().unwrap().is_empty(),
            "{changed}: {plan}"
        );
    }
}

#[test]
fn jest_base_object_assign_stmt_tracks_setup_file() {
    for changed in ["setup/env.js", "jest.base.cjs"] {
        let plan = run_plan("jest-base-object-assign-stmt", changed);
        assert_eq!(selected(&plan), vec!["src/app.test.js"], "{changed}: {plan}");
        assert!(
            plan["warnings"].as_array().unwrap().is_empty(),
            "{changed}: {plan}"
        );
    }
}

#[test]
fn jest_factory_spread_arg_warns_and_keeps_named_setup() {
    for changed in ["setup.js", "jest.factory.cjs"] {
        let plan = run_plan("jest-factory-spread-arg", changed);
        assert_eq!(selected(&plan), vec!["src/app.test.js"], "{changed}: {plan}");
        assert_eq!(plan["fallback_triggered"], true, "{changed}: {plan}");
        assert!(
            !plan["warnings"].as_array().unwrap().is_empty(),
            "{changed}: {plan}"
        );
    }
}

#[test]
fn jest_json_empty_override_clears_earlier_setups_and_mapper() {
    for changed in ["setup/old-env.js", "setup/old-after.js", "src/old.js"] {
        let plan = run_plan("jest-json-empty-override", changed);
        assert!(
            selected(&plan).is_empty(),
            "{changed} should be cleared by base-b.json: {plan}"
        );
    }
}

#[test]
fn jest_factory_default_param_and_undefined_use_default_object() {
    for fixture in [
        "jest-factory-default-param",
        "jest-factory-default-param-undefined",
    ] {
        for changed in ["setup/after.js", "setup/env.js", "jest.base.cjs"] {
            let plan = run_plan(fixture, changed);
            assert_eq!(selected(&plan), vec!["src/app.test.js"], "{fixture}/{changed}: {plan}");
            assert!(
                plan["warnings"].as_array().unwrap().is_empty(),
                "{fixture}/{changed}: {plan}"
            );
        }
    }
}

#[test]
fn jest_factory_unreadable_and_destructured_defaults_warn() {
    for fixture in [
        "jest-factory-default-param-unread",
        "jest-factory-destructured-default",
    ] {
        let plan = run_plan(fixture, "jest.base.cjs");
        assert_eq!(selected(&plan), vec!["src/app.test.js"], "{fixture}: {plan}");
        assert_eq!(plan["fallback_triggered"], true, "{fixture}: {plan}");
        assert!(
            !plan["warnings"].as_array().unwrap().is_empty(),
            "{fixture}: {plan}"
        );
    }
}
