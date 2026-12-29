// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{cargo_workspace_fixture, plan_cargo_in, selected_files};
#[test]
fn forwarded_features_select_runnable_tests_and_binaries() {
    for fixture in [
        "optional-deps",
        "forward-bins",
        "forward-extras",
        "conditional-forward",
        "conditional-bins",
    ] {
        let root = cargo_workspace_fixture().with_file_name(fixture);
        let plan = plan_cargo_in(&root, &["--changed-file", "Cargo.toml"]);
        insta::assert_snapshot!(
            fixture,
            serde_json::to_string_pretty(&plan["execution_targets"]).unwrap()
        );
    }
}
#[test]
fn unconditional_sibling_keeps_its_selector_in_a_scoped_plan() {
    let root = cargo_workspace_fixture().with_file_name("conditional-forward");
    let plan = plan_cargo_in(
        &root,
        &[
            "--changed-file",
            "Cargo.toml",
            "--include-glob",
            "tests/explicit.rs",
        ],
    );
    insta::assert_snapshot!(serde_json::to_string_pretty(&plan["execution_targets"]).unwrap());
}

#[test]
fn opaque_includes_cannot_hide_behind_an_exact_reader() {
    let root = cargo_workspace_fixture().with_file_name("opaque");
    let plan = plan_cargo_in(&root, &["--changed-file", "fixtures/data.txt"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(
        selected_files(&plan),
        ["tests/bytes.rs", "tests/exact.rs", "tests/text.rs"]
    );
}

#[test]
fn changing_a_path_constructor_reaches_literal_and_computed_joins() {
    let root = cargo_workspace_fixture().with_file_name("constructors");
    let plan = plan_cargo_in(&root, &["--changed-file", "tests/helpers/mod.rs"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    for file in ["tests/plain.rs", "tests/literal.rs", "tests/computed.rs"] {
        assert!(selected_files(&plan).contains(&file), "{plan:#}");
    }
}

#[test]
fn opaque_readers_run_even_when_another_test_traces_the_change() {
    for (fixture, changed) in [
        ("format-reader", "src/lib.rs"),
        ("opaque-expression", "src/lib.rs"),
        ("unknown-path-join", "src/lib.rs"),
        ("opaque-join", "fixtures/data.txt"),
        ("dynamic-root", "category/fixtures/input.json"),
        ("bounded-reader", "fixtures/cat/case/data.txt"),
    ] {
        let root = cargo_workspace_fixture().with_file_name(fixture);
        let plan = plan_cargo_in(&root, &["--changed-file", changed]);
        assert_eq!(plan["fallback_triggered"], true, "{fixture}: {plan:#}");
        let targets: Vec<_> = plan["execution_targets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|target| target["runner_args"].as_array().unwrap())
            .collect();
        for name in ["exact", "opaque"] {
            assert!(
                targets
                    .iter()
                    .any(|args| args.len() == 6 && args[4] == "--test" && args[5] == name),
                "{fixture}: {plan:#}"
            );
        }
    }
}

#[test]
fn thread_joins_and_parsed_macro_arguments_preserve_narrow_selection() {
    let root = cargo_workspace_fixture().with_file_name("static-arguments");
    let plan = plan_cargo_in(&root, &["--changed-file", "src/lib.rs"]);
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    assert_eq!(selected_files(&plan), ["tests/exact.rs"]);
}

#[test]
fn default_dependency_features_enable_only_strong_optional_targets() {
    let root = cargo_workspace_fixture().with_file_name("optional-deps");
    let plan = plan_cargo_in(&root, &["--changed-file", "Cargo.toml"]);
    assert_eq!(
        selected_files(&plan),
        ["tests/enabled.rs", "tests/explicit.rs"],
        "{plan:#}"
    );
    let direct = plan_cargo_in(&root, &["--changed-file", "tests/enabled.rs"]);
    assert_eq!(selected_files(&direct), ["tests/enabled.rs"], "{direct:#}");
    assert_eq!(
        direct["execution_targets"][0]["runner_args"][5], "enabled",
        "{direct:#}"
    );
}

#[test]
fn unchanged_opaque_source_include_keeps_its_test_alongside_an_exact_reader() {
    let root = cargo_workspace_fixture().with_file_name("opaque-source");
    let plan = plan_cargo_in(&root, &["--changed-file", "tests/common/shared.rs"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    let targets: Vec<_> = plan["execution_targets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|target| target["runner_args"][5].as_str().unwrap())
        .collect();
    assert_eq!(targets, ["exact", "indirect"], "{plan:#}");
}

#[test]
fn mixed_modules_keep_external_siblings_at_the_entry_and_below_it() {
    let root = cargo_workspace_fixture().with_file_name("mixed-modules");
    for (file, expected) in [
        ("src/lib.rs", vec!["--lib"]),
        ("src/outer.rs", vec!["--lib"]), // inline tests prove no users
        ("src/outer/external.rs", vec!["--lib", "--", "outer::external::"]),
    ] {
        let plan = plan_cargo_in(&root, &["--changed-file", file]);
        let targets = plan["execution_targets"].as_array().unwrap();
        assert_eq!(targets.len(), 1, "{file}: {plan:#}");
        assert_eq!(
            &targets[0]["runner_args"].as_array().unwrap()[4..],
            expected,
            "{file}: {plan:#}"
        );
    }
}

#[test]
fn opaque_item_can_define_the_only_library_test_and_hide_its_input() {
    for name in ["cfg-reader", "custom-include"] {
        let root = cargo_workspace_fixture().with_file_name(name);
        let plan = plan_cargo_in(&root, &["--changed-file", "fixtures/data.txt"]);
        assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
        let targets = plan["execution_targets"].as_array().unwrap();
        assert_eq!(targets.len(), 2, "{plan:#}");
        assert_eq!(targets[0]["runner_args"][4], "--lib");
        assert_eq!(targets[0]["runner_args"].as_array().unwrap().len(), 5);
        assert_eq!(targets[1]["runner_args"][5], "exact");
    }
}

#[test]
fn glob_imports_preserve_fallback_only_in_their_scope() {
    for (fixture, fallback) in [
        ("glob-include-item", true),
        ("glob-include-block", true),
        ("glob-include-unrelated", false),
    ] {
        let root = cargo_workspace_fixture().with_file_name(fixture);
        let plan = plan_cargo_in(&root, &["--changed-file", "fixtures/data.txt"]);
        assert_eq!(plan["fallback_triggered"], fallback, "{fixture}: {plan:#}");
        insta::assert_snapshot!(fixture, serde_json::to_string_pretty(&plan).unwrap());
    }
}

#[test]
fn glob_import_keeps_a_literal_fragment_in_a_fragment_only_plan() {
    let root = cargo_workspace_fixture().with_file_name("glob-include-fragment");
    let fragment = "src/fragment.rs";
    let plan = plan_cargo_in(
        &root,
        &["--include-glob", fragment, "--changed-file", fragment],
    );
    assert_eq!(selected_files(&plan), [fragment], "{plan:#}");
    assert_eq!(plan["execution_targets"][0]["runner_args"][4], "--lib");
    insta::assert_snapshot!(serde_json::to_string_pretty(&plan).unwrap());
}

#[test]
fn possible_glob_macro_read_keeps_fallback_for_the_fixture_owner() {
    let root = cargo_workspace_fixture().with_file_name("glob-include-cross-package");
    let plan = plan_cargo_in(&root, &["--changed-file", "owner/fixtures/data.txt"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(
        selected_files(&plan),
        ["caller/tests/possible.rs", "owner/tests/indirect.rs"],
        "{plan:#}"
    );
    insta::assert_snapshot!(serde_json::to_string_pretty(&plan).unwrap());
}

#[test]
fn qualified_include_keeps_the_library_target_when_only_the_fragment_is_allowed() {
    let fragment = "src/included_part.rs";
    let plan = plan_cargo_in(
        &super::includes_fixture(),
        &["--include-glob", fragment, "--changed-file", fragment],
    );
    assert_eq!(selected_files(&plan), [fragment], "{plan:#}");
    let target = &plan["execution_targets"][0];
    assert_eq!(target["project"], "inc_pkg", "{plan:#}");
    assert_eq!(target["runner_args"][4], "--lib", "{plan:#}");
}

#[test]
fn opaque_library_macros_can_read_inputs_outside_fixture_directories() {
    let root = cargo_workspace_fixture().with_file_name("library-alias");
    let plan = plan_cargo_in(&root, &["--changed-file", "data/template.json"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(selected_files(&plan), ["tests/read.rs"], "{plan:#}");
    assert_eq!(plan["execution_targets"][0]["runner_args"][5], "read");
}

#[test]
fn generated_library_code_requires_an_unfiltered_target() {
    let root = cargo_workspace_fixture().with_file_name("generated-library");
    let plan = plan_cargo_in(&root, &["--changed-file", "src/lib.rs"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(selected_files(&plan), ["src/lib.rs"], "{plan:#}");
    assert_eq!(plan["execution_targets"][0]["runner_args"][4], "--lib");
}

#[test]
fn opaque_library_include_runs_even_when_an_integration_test_traces_exactly() {
    let root = cargo_workspace_fixture().with_file_name("opaque-library");
    let plan = plan_cargo_in(&root, &["--changed-file", "tests/common/shared.rs"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    insta::assert_snapshot!(serde_json::to_string_pretty(&plan["execution_targets"]).unwrap());
}

#[test]
fn patched_build_script_reaches_only_consumers_and_runnable_targets() {
    let root = cargo_workspace_fixture().with_file_name("patched");
    let plan = plan_cargo_in(&root, &["--changed-file", "engine/build.rs"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    insta::assert_snapshot!(serde_json::to_string_pretty(&plan["execution_targets"]).unwrap());
}

#[test]
fn opted_in_examples_and_benches_can_be_selected_individually() {
    let root = cargo_workspace_fixture().with_file_name("patched");
    for (file, flag, name) in [
        ("consumer/examples/nested/main.rs", "--example", "nested"),
        ("consumer/custom/demo.rs", "--example", "explicit"),
        ("consumer/benches/fast.rs", "--bench", "fast"),
        ("consumer/custom/perf.rs", "--bench", "custom"),
    ] {
        let plan = plan_cargo_in(&root, &["--changed-file", file]);
        assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
        assert_eq!(selected_files(&plan), [file], "{plan:#}");
        let args = &plan["execution_targets"][0]["runner_args"];
        assert_eq!(args[4], flag, "{plan:#}");
        assert_eq!(args[5], name, "{plan:#}");
    }
}

#[test]
fn all_environment_keeps_the_same_runnable_targets_as_workspace_fallback() {
    let root = cargo_workspace_fixture().with_file_name("patched");
    let all = plan_cargo_in(
        &root,
        &["--environment", "all", "--changed-file", "engine/build.rs"],
    );
    let workspace = plan_cargo_in(&root, &["--changed-file", "Cargo.toml"]);
    assert_eq!(
        all["execution_targets"].as_array().unwrap().len(),
        7,
        "{all:#}"
    );
    assert_eq!(all["execution_targets"], workspace["execution_targets"]);
}

#[test]
fn either_patch_version_keeps_its_consumer_despite_an_exact_local_test() {
    let root = cargo_workspace_fixture().with_file_name("multiple-patches");
    for file in ["old/src/lib.rs", "new/src/lib.rs"] {
        let plan = plan_cargo_in(&root, &["--changed-file", file]);
        assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
        assert_eq!(
            selected_files(&plan),
            ["consumer/src/lib.rs", file],
            "{plan:#}"
        );
    }
}

#[test]
fn opaque_source_hosts_keep_configured_triggers_but_discovered_tests_opt_out() {
    let root = cargo_workspace_fixture().with_file_name("opaque-trigger");
    let source = plan_cargo_in(&root, &["--changed-file", "core/src/lib.rs"]);
    let test = plan_cargo_in(&root, &["--changed-file", "core/tests/local.rs"]);
    assert!(
        selected_files(&source).contains(&"smoke/tests/smoke.rs"),
        "{source:#}"
    );
    assert!(
        !selected_files(&test).contains(&"smoke/tests/smoke.rs"),
        "{test:#}"
    );
    insta::assert_snapshot!(serde_json::to_string_pretty(&source["execution_targets"]).unwrap());
}

#[test]
fn cargo_selection_recall() {
    for (fixture, changed) in [
        ("production-include", "src/shared.rs"),
        ("unresolved-include", "src/shared.inc"),
        ("glob-standard", "src/hidden.rs"),
        ("shadowed-standard", "src/hidden.rs"),
        ("legacy-bench", "src/bench.rs"),
        ("legacy-main-bench", "src/main.rs"),
        ("auto-main", "src/checks.rs"),
        ("auto-bin", "src/bin/checks/mod.rs"),
        ("legacy-bin", "src/checks.rs"),
        ("static-arguments", "src/lib.rs"),
    ] {
        let root = cargo_workspace_fixture().with_file_name(fixture);
        let plan = plan_cargo_in(&root, &["--changed-file", changed]);
        insta::assert_snapshot!(
            fixture,
            serde_json::to_string_pretty(&plan["execution_targets"]).unwrap()
        );
    }
}

#[test]
fn changed_generated_include_host_runs_the_package() {
    let root = cargo_workspace_fixture().with_file_name("generated-include");
    let plan = plan_cargo_in(&root, &["--changed-file", "src/lib.rs"]);
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(selected_files(&plan), ["src/lib.rs", "tests/smoke.rs"]);
}

#[test]
fn opted_in_benches_keep_shared_tests_and_custom_harnesses() {
    let root = cargo_workspace_fixture().with_file_name("bench-roots");
    for changed in ["tests/smoke.rs", "benches/measure.rs"] {
        let plan = plan_cargo_in(&root, &["--changed-file", changed]);
        insta::assert_snapshot!(
            changed.replace('/', "-"),
            serde_json::to_string_pretty(&plan["execution_targets"]).unwrap()
        );
    }
}

#[test]
fn reader_scope_and_manifest_ownership() {
    for (fixture, changed, options, snapshot) in [
        ("reader-scope", "app/tests/a.rs", &[][..], "independent"),
        (
            "reader-scope",
            "app/tests/a.rs",
            &["--config", "all.yml"],
            "configured",
        ),
        (
            "reader-scope",
            "app/tests/a.rs",
            &["--config", "dependent.yml"],
            "transitive",
        ),
        (
            "virtual",
            "nested/Cargo.toml",
            &["--global-config-fallback=false"],
            "nested",
        ),
        (
            "virtual",
            "nested/Cargo.toml",
            &["--global-config-fallback=true"],
            "global",
        ),
        (
            "virtual",
            "Cargo.toml",
            &["--global-config-fallback=false"],
            "combined",
        ),
        ("virtual-member", "nested/Cargo.toml", &[], "virtual-member"),
        ("member-config-patch", "input.txt", &[], "member-config-patch"),
        ("legacy-patch", "input.txt", &[], "legacy-patch"),
        ("patched-reader", "input.txt", &[], "patched-reader"),
        ("feature", "tests/a.rs", &[], "feature"),
        ("shadow", "tests/a.rs", &[], "shadow"),
        ("opaque-cfg", "tests/a.rs", &[], "opaque-cfg"),
        ("alias", "tests/a.rs", &[], "alias"),
        ("std-alias", "tests/a.rs", &[], "std-alias"),
    ] {
        let root = cargo_workspace_fixture().with_file_name(fixture);
        let mut args = vec!["--changed-file", changed];
        args.extend_from_slice(options);
        let plan = plan_cargo_in(&root, &args);
        let selection = serde_json::json!({
            "fallback": plan["fallback_triggered"],
            "files": selected_files(&plan),
        });
        insta::assert_snapshot!(snapshot, serde_json::to_string_pretty(&selection).unwrap());
    }
}

#[test]
fn mixed_commands_preserve_native_groups() {
    let root = cargo_workspace_fixture().with_file_name("mixed-native");
    for report in ["report.json", "focused.json"] {
        let output = super::run(&[
            "tests", "plan", "--full-suite-threshold=off",
            "--root",
            root.to_str().unwrap(),
            "--changes",
            report,
            "--format",
            "commands",
        ]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        insta::assert_snapshot!(report, super::stdout(&output));
    }
}

#[test]
fn unchanged_cargo_readers_preserve_indirect_tests_and_selective_controls() {
    for (fixture, fallback) in [
        ("item-shadow", true),
        ("item-builtin", false),
        ("macro-input", true),
        ("macro-invoked", true),
        ("macro-pure", false),
        ("std-alias-reader", true),
        ("config-patch", true),
        ("config-both", false),
    ] {
        let root = cargo_workspace_fixture().with_file_name(fixture);
        let plan = plan_cargo_in(&root, &["--changed-file", "fixtures/data.txt"]);
        let mut expected = vec!["tests/exact.rs"];
        expected.extend(fallback.then_some("tests/indirect.rs"));
        assert_eq!(selected_files(&plan), expected, "{fixture}: {plan:#}");
        assert_eq!(plan["fallback_triggered"], fallback, "{fixture}: {plan:#}");
        insta::assert_snapshot!(fixture, serde_json::to_string_pretty(&plan).unwrap());
    }
}

#[test]
fn disabled_external_fallback() {
    let root = cargo_workspace_fixture().with_file_name("cargo-external-targets");
    for mixed in [false, true] {
        let mut args = vec!["--environment", "ci", "--changed-file", "shared/tests/disabled.rs", "--changed-file", "shared/tests/smoke.rs"];
        if mixed {
            args.extend(["--changed-file", "shared/tests/unrelated.rs"]);
        }
        let plan = plan_cargo_in(&root, &args);
        assert_eq!(plan["fallback_triggered"], mixed);
        let summary = serde_json::json!({
            "files": selected_files(&plan),
            "unaccounted": plan["unaccounted_changed_files"],
            "warnings": plan["warnings"],
        });
        insta::assert_snapshot!(format!("disabled-{mixed}"), serde_json::to_string_pretty(&summary).unwrap());
    }
}

#[test]
fn unaccounted_cargo_fallback_keeps_requested_scope() {
    let root = cargo_workspace_fixture().with_file_name("cargo-external-targets");
    let plan = plan_cargo_in(
        &root,
        &[
            "--environment",
            "ci",
            "--include-glob",
            "shared/tests/**",
            "--changed-file",
            "shared/tests/unrelated.rs",
        ],
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(selected_files(&plan), ["shared/tests/smoke.rs"]);
}

#[test]
fn disabled_entry_read_as_data_keeps_its_reader() {
    let root = cargo_workspace_fixture().with_file_name("disabled-reader");
    let plan = plan_cargo_in(
        &root,
        &["--environment", "ci", "--changed-file", "shared/tests/disabled.rs"],
    );
    assert_eq!(plan["fallback_triggered"], true, "{plan:#}");
    assert_eq!(selected_files(&plan), ["shared/tests/smoke.rs"]);
    insta::assert_snapshot!(serde_json::to_string_pretty(&plan["execution_targets"]).unwrap());
}
