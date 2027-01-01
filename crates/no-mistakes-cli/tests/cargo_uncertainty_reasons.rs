// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{cargo_workspace_fixture, plan_cargo_in, selected_files};

fn selection(name: &str, args: &[&str]) -> String {
    let root = cargo_workspace_fixture().with_file_name(name);
    let plan = plan_cargo_in(&root, args);
    let reasons: Vec<_> = plan["fallback_reason"]
        .as_str()
        .map(|reason| reason.split("; ").collect())
        .unwrap_or_default();
    serde_json::to_string_pretty(&serde_json::json!({
        "files": selected_files(&plan),
        "reasons": reasons,
    }))
    .unwrap()
}

#[test]
fn a_widened_plan_names_the_condition_and_line() {
    for (key, changed) in [
        ("macro", "upstream_macro/src/macro_def.rs"),
        ("read", "app_read/tests/a.rs"),
        ("include", "app_include/tests/a.rs"),
        ("missing-include", "app_missing/tests/a.rs"),
        ("invoke", "app_invoke/tests/a.rs"),
        ("parse", "upstream_parse/src/parse_failure.rs"),
    ] {
        insta::assert_snapshot!(
            format!("owned-{key}"),
            selection("uncertainty-owned", &["--changed-file", changed])
        );
    }
}

// `tool` is not listed. `client` depends on it and `app` does not, so only
// `client` is added, and nothing when no listed package depends on it.
#[test]
fn an_unlisted_crates_reader_counts_for_its_listed_dependents() {
    for (key, changed, config) in [
        ("uncertain", "app/tests/a.rs", "dependent.yml"),
        ("changed", "tool/src/lib.rs", "dependent.yml"),
        ("no-dependent", "tool/src/lib.rs", ".no-mistakes.yml"),
    ] {
        insta::assert_snapshot!(
            format!("unlisted-{key}"),
            selection(
                "reader-scope",
                &["--changed-file", changed, "--config", config]
            )
        );
    }
}

// A test of any package can read a fixture, so dependents do not bound it.
#[test]
fn an_unlisted_crates_fixture_keeps_the_whole_suite() {
    insta::assert_snapshot!(selection(
        "unlisted-fixture-reader",
        &["--changed-file", "tool/fixtures/read.rs"],
    ));
}

// Two packages compile `shared/util.rs`, so neither owns it.
#[test]
fn a_file_several_packages_compile_counts_for_each() {
    for (key, changed) in [("data", "data/values.txt"), ("other", "third/src/lib.rs")] {
        insta::assert_snapshot!(
            format!("shared-{key}"),
            selection("shared-helper", &["--changed-file", changed])
        );
    }
}

// `clean.rs` can be judged and `broken.rs` cannot, so only the packages that
// compile `broken.rs` are added, and only when a configured package runs them.
#[test]
fn a_shared_file_counts_only_when_cargo_cannot_judge_it() {
    for (key, config) in [
        ("broken", &[][..]),
        ("unconfigured", &["--config", "only-a.yml"]),
    ] {
        let mut args = vec!["--changed-file", "data/values.txt"];
        args.extend_from_slice(config);
        insta::assert_snapshot!(format!("shared-{key}"), selection("shared-kinds", &args));
    }
}

// `starts` runs `cargo run -p tool` without depending on `tool`, so the
// dependents do not bound a changed file that such a binary is built from.
#[test]
fn an_unlisted_crates_changed_binary_keeps_the_whole_suite() {
    for (key, changed) in [
        ("main", "tool/src/main.rs"),
        ("automatic", "binonly/src/bin/x.rs"),
        ("declared", "declared/cli/run.rs"),
        ("library-beside-main", "mixed/src/lib.rs"),
        ("library-only", "plain/src/lib.rs"),
        ("library-under-binary", "base/src/lib.rs"),
        ("test-only", "tool/tests/integration.rs"),
        ("test-only-unresolved", "tool/tests/opaque.rs"),
        ("test-only-fixture", "tool/tests/fixtures/opaque_fixture.rs"),
        ("unit-test-only", "tool/src/testonly.rs"),
        ("embedded-str", "tool/src/gen.rs"),
        ("embedded-bytes", "tool/src/bytes.rs"),
        ("build-input", "tool/src/tmpl.rs"),
        ("product-repo-suffix", "tool/fixtures/data.rs"),
        ("include-product", "tool/src/inc.rs"),
        ("undeclared", "tool/src/orphan.rs"),
        ("unchanged-unresolved", "other/README.md"),
        ("unchanged", "other/tests/unit.rs"),
        ("autobins-off", "manual/src/bin/x.rs"),
    ] {
        insta::assert_snapshot!(
            format!("binary-{key}"),
            selection("unlisted-binary", &["--changed-file", changed])
        );
    }
}

#[test]
fn an_incomplete_build_script_keeps_test_only_files_wide() {
    for (key, changed) in [
        ("same-package", "tool/src/testonly.rs"),
        ("another-package", "other/src/testonly.rs"),
    ] {
        insta::assert_snapshot!(
            format!("incomplete-build-{key}"),
            selection("unlisted-incomplete-build", &["--changed-file", changed])
        );
    }
}

// `paths` puts the local `tool` in place of the registry one, so no manifest
// shows that `app` depends on it.
#[test]
fn a_paths_override_keeps_the_whole_suite() {
    for (key, fixture) in [
        ("override", "paths-override"),
        ("none", "paths-override-none"),
    ] {
        insta::assert_snapshot!(
            format!("paths-{key}"),
            selection(fixture, &["--changed-file", "tool/src/lib.rs"])
        );
    }
}

#[test]
fn cargo_script_paths() {
    let root = cargo_workspace_fixture().with_file_name("script-paths");
    for (changed, rebuild) in [
        ("glint/src/build.rs", false),
        ("glint/build.rs", true),
        ("loom/tools/prepare.rs", true),
        ("loom/tools/helpers.rs", true),
        ("loom/tools/emit.rs", true),
        ("loom/tools/label.txt", true),
        ("loom/build.rs", false),
        ("reed/build.rs", false),
    ] {
        let plan = plan_cargo_in(&root, &["--changed-file", changed]);
        let files = selected_files(&plan);
        assert_eq!(
            files.contains(&"kite/src/lib.rs"),
            rebuild,
            "{changed}: {plan:#}"
        );
        assert_eq!(
            plan["fallback_reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("requires dependent crate rebuild")),
            rebuild,
            "{changed}: {plan:#}"
        );
        if changed == "glint/src/build.rs" {
            assert!(files.contains(&changed));
            assert_eq!(plan["fallback_triggered"], false);
        }
    }
}

#[test]
fn cargo_script_paths_keep_deleted_default() {
    let root = cargo_workspace_fixture().with_file_name("script-paths");
    let plan = plan_cargo_in(&root, &["--changes", "deleted.json"]);
    assert_eq!(
        selected_files(&plan),
        ["fern/src/lib.rs", "kite/src/lib.rs"]
    );
}

#[test]
fn cargo_script_modules_rebuild_dependents() {
    let root = cargo_workspace_fixture().with_file_name("script-modules");
    let mut missed = Vec::new();
    for changed in [
        "glint/src/build.rs",
        "glint/local/build.rs",
        "glint/helper/build.rs",
        "glint/hidden/build.rs",
        "glint/assets/build.rs",
        "glint/fixtures/build.rs",
        "glint/rows.rs",
        "glint/fixtures/labels.txt",
        "loom/build/build.rs",
        "loom/build/emit.rs",
        "opal/build/build.rs",
        "opal/src/hidden.rs",
    ] {
        let plan = plan_cargo_in(&root, &["--changed-file", changed]);
        if !selected_files(&plan).contains(&"kite/src/lib.rs") {
            missed.push(changed);
        }
    }
    assert!(missed.is_empty(), "missing dependent for {missed:?}");
    let sibling = plan_cargo_in(&root, &["--changed-file", "glint/assets-other/build.rs"]);
    assert!(
        !selected_files(&sibling).contains(&"kite/src/lib.rs"),
        "{sibling:#}"
    );
}

#[test]
fn cargo_script_modules_keep_uncertain_changes() {
    let root = cargo_workspace_fixture().with_file_name("script-modules");
    for args in [
        ["--changes", "deleted.json"],
        ["--changed-file", "mist/hidden.rs"],
    ] {
        let plan = plan_cargo_in(&root, &args);
        assert!(
            selected_files(&plan).contains(&"kite/src/lib.rs"),
            "{plan:#}"
        );
    }
    let readme = plan_cargo_in(&root, &["--changes", "deleted-readme.json"]);
    assert!(selected_files(&readme).is_empty(), "{readme:#}");
    let test = plan_cargo_in(&root, &["--changes", "deleted-test.json"]);
    assert_eq!(selected_files(&test), ["glint/src/lib.rs"], "{test:#}");
}

#[test]
fn cargo_script_read_in_another_package_selects_the_reader() {
    let root = cargo_workspace_fixture().with_file_name("script-modules");
    let plan = plan_cargo_in(&root, &["--changed-file", "kite/fixtures/seed.rs"]);
    assert_eq!(
        selected_files(&plan),
        ["glint/src/lib.rs", "kite/src/lib.rs"],
        "{plan:#}"
    );
}

#[test]
fn cargo_script_deleted_resource_retains_its_reader() {
    let root = cargo_workspace_fixture().with_file_name("script-shared");
    for changes in ["deleted-resource.json", "deleted-fragment.json"] {
        let plan = plan_cargo_in(&root, &["--changes", changes]);
        assert!(
            selected_files(&plan).contains(&"kite/src/lib.rs")
                && selected_files(&plan).contains(&"cove/reader/src/lib.rs"),
            "{plan:#}"
        );
    }
}

#[test]
fn cargo_script_shared_root_keeps_library_module_resolution() {
    let root = cargo_workspace_fixture().with_file_name("script-shared");
    let plan = plan_cargo_in(&root, &["--changed-file", "dune/src/build/helper.rs"]);
    assert!(
        selected_files(&plan).contains(&"kite/src/lib.rs"),
        "{plan:#}"
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
}

#[test]
fn cargo_script_shared_helper_keeps_both_readers() {
    let root = cargo_workspace_fixture().with_file_name("script-shared");
    let plan = plan_cargo_in(&root, &["--changed-file", "cove/fixtures/shared.rs"]);
    let selected = selected_files(&plan);
    for test in [
        "cove/reader/src/lib.rs",
        "cove/second/src/lib.rs",
        "kite/src/lib.rs",
    ] {
        assert!(selected.contains(&test), "{plan:#}");
    }
    for lib in ["cove/second/src/lib.rs", "cove/reader/src/lib.rs"] {
        let lib_plan = plan_cargo_in(&root, &["--changed-file", lib]);
        assert!(
            !lib_plan["fallback_reason"]
                .as_str()
                .is_some_and(|r| r.contains("requires dependent crate rebuild")),
            "{lib}: {lib_plan:#}"
        );
        if lib == "cove/reader/src/lib.rs" {
            assert!(
                !selected_files(&lib_plan).contains(&"kite/src/lib.rs"),
                "{lib}: {lib_plan:#}"
            );
        }
    }
}

#[test]
fn cargo_script_mounted_lib_keeps_ordinary_tracing_and_adds_script_dependents() {
    let root = cargo_workspace_fixture().with_file_name("script-mounted-lib");
    let args_for = |plan: &serde_json::Value, pkg: &str| -> Option<Vec<String>> {
        plan["execution_targets"]
            .as_array()?
            .iter()
            .find(|t| t["project"] == pkg)?["runner_args"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
    };
    for (changed, kite_filter) in [
        ("kite/src/x.rs", "x::"),
        ("kite/src/x/nested.rs", "x::"),
        ("kite/src/y.rs", "y::tests::"),
    ] {
        let plan = plan_cargo_in(&root, &["--changed-file", changed]);
        let kite_args = args_for(&plan, "kite").unwrap_or_else(|| panic!("{changed}: {plan:#}"));
        let app_args = args_for(&plan, "app").unwrap_or_else(|| panic!("{changed}: {plan:#}"));
        assert!(
            kite_args.iter().any(|a| a == kite_filter),
            "{changed}: {plan:#}"
        );
        assert!(app_args.contains(&"app".to_string()), "{changed}: {plan:#}");
        assert!(args_for(&plan, "glint").is_some(), "{changed}: {plan:#}");
        assert!(args_for(&plan, "reed").is_some(), "{changed}: {plan:#}");
    }
    let own = plan_cargo_in(&root, &["--changed-file", "glint/src/own.rs"]);
    assert!(
        args_for(&own, "glint").is_some() && args_for(&own, "reed").is_some(),
        "{own:#}"
    );
    assert!(
        own["fallback_reason"]
            .as_str()
            .is_some_and(|r| r.contains("requires dependent crate rebuild")),
        "{own:#}"
    );
    let lib = plan_cargo_in(&root, &["--changed-file", "glint/src/lib.rs"]);
    assert!(
        args_for(&lib, "glint").is_some() && args_for(&lib, "reed").is_none(),
        "{lib:#}"
    );
    assert!(
        !lib["fallback_reason"]
            .as_str()
            .is_some_and(|r| r.contains("requires dependent crate rebuild")),
        "{lib:#}"
    );
    let other = plan_cargo_in(&root, &["--changed-file", "kite/src/other.rs"]);
    let other_kite = args_for(&other, "kite").unwrap_or_else(|| panic!("{other:#}"));
    assert!(other_kite.iter().any(|a| a == "other::"), "{other:#}");
    for pkg in ["app", "glint", "reed"] {
        assert!(args_for(&other, pkg).is_none(), "{pkg}: {other:#}");
    }
}

#[test]
fn cargo_package_fallback_explains_the_only_change_without_claiming_coverage() {
    let root = cargo_workspace_fixture().with_file_name("package-origin");
    let plan = plan_cargo_in(&root, &["--changed-file", "src/lib.rs"]);
    assert_eq!(
        plan["unaccounted_changed_files"],
        serde_json::json!(["src/lib.rs"])
    );
    assert_eq!(
        plan["selected_tests"][0]["reasons"],
        serde_json::json!([{
            "changed_file": "src/lib.rs",
            "path": ["src/lib.rs", "tests/check.rs"],
            "via": ["cargo package fallback"]
        }])
    );
}

#[test]
fn cargo_why_prefers_the_exact_reader_over_package_fallback() {
    let root = cargo_workspace_fixture().with_file_name("format-conditional");
    let output = super::run(&[
        "tests",
        "why",
        "tests/exact.rs",
        "--framework",
        "cargo",
        "--root",
        root.to_str().unwrap(),
        "--changed",
        "fixtures/data.txt",
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let paths: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(paths["fixtures/data.txt"][0]["via"], "resource");
    assert!(paths["fixtures/data.txt"][0]["fallback_reason"].is_string());
}
