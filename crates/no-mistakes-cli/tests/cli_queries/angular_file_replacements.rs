fn angular_root(case: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/angular-file-replacements")
            .join(case),
    )
}

fn angular_plan(case: &str, changed: &str, extra: &[&str]) -> serde_json::Value {
    let root = angular_root(case);
    let mut args = vec![
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        changed,
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ];
    args.extend_from_slice(extra);
    json(&run(&args))
}

fn selected_tests(plan: &serde_json::Value) -> Vec<String> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap().to_string())
        .collect()
}

fn warning_types(plan: &serde_json::Value) -> Vec<String> {
    plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|warning| warning["type"].as_str().unwrap().to_string())
        .collect()
}

fn angular_dependents(case: &str, file: &str, extra: &[&str]) -> Vec<(String, Vec<String>)> {
    let root = angular_root(case);
    let mut args = vec![
        "dependents",
        file,
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ];
    args.extend_from_slice(extra);
    json(&run(&args))["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            let via = entry["via"].as_array().unwrap();
            (
                entry["path"].as_str().unwrap().to_string(),
                via.iter()
                    .map(|kind| kind.as_str().unwrap().to_string())
                    .collect(),
            )
        })
        .collect()
}

#[test]
fn angular_dependents_show_every_declared_variant() {
    let service = "libs/ledger/src/ledger.service.ts";
    for file in [
        "apps/atlas/src/runtime.atlas.dev.ts",
        "apps/atlas/src/runtime.atlas.prod.ts",
        "apps/borealis/src/runtime.borealis.ts",
    ] {
        let files = angular_dependents(
            "two-apps",
            file,
            &["--relationship", "angular-file-replacement"],
        );
        assert_eq!(
            files,
            vec![(
                service.to_string(),
                vec!["angular-file-replacement".to_string()]
            )],
            "{file}"
        );
    }
}

#[test]
fn angular_replacement_keeps_the_original_import_edge() {
    let files = angular_dependents(
        "two-apps",
        "libs/ledger/src/runtime.ts",
        &["--relationship", "import", "--depth", "1"],
    );
    assert_eq!(
        files,
        vec![(
            "libs/ledger/src/ledger.service.ts".to_string(),
            vec!["import".to_string()]
        )]
    );
}

#[test]
fn angular_dependents_never_mix_two_builds_in_one_path() {
    // The development replacement reaches `ledger.service.ts`, and the
    // production replacement of `flags.ts` would reach `audit.ts` through it.
    // Only the production file's own path does.
    let dev = angular_dependents("two-apps", "apps/atlas/src/runtime.atlas.dev.ts", &[]);
    assert!(
        dev.iter()
            .all(|(path, _)| path != "libs/ledger/src/audit.ts"),
        "{dev:?}"
    );
    let prod = angular_dependents("two-apps", "apps/atlas/src/flags.atlas.prod.ts", &[]);
    assert_eq!(
        prod,
        vec![(
            "libs/ledger/src/audit.ts".to_string(),
            vec!["angular-file-replacement".to_string()]
        )]
    );
}

#[test]
fn angular_two_apps_select_only_the_spec_of_the_app_that_builds_with_the_file() {
    for (file, spec) in [
        (
            "apps/atlas/src/runtime.atlas.dev.ts",
            "apps/atlas/src/ledger.atlas.spec.ts",
        ),
        (
            "apps/borealis/src/runtime.borealis.ts",
            "apps/borealis/src/ledger.borealis.spec.ts",
        ),
    ] {
        let plan = angular_plan("two-apps", file, &[]);
        assert_eq!(selected_tests(&plan), vec![spec.to_string()], "{plan}");
        assert_eq!(
            plan["selected_tests"][0]["reasons"][0]["via"],
            serde_json::json!(["angular-file-replacement", "dependency"])
        );
        assert!(warning_types(&plan).is_empty(), "{plan}");
    }
}

#[test]
fn angular_production_variant_selects_no_test_when_tests_build_development() {
    for file in [
        "apps/atlas/src/runtime.atlas.prod.ts",
        "apps/atlas/src/flags.atlas.prod.ts",
    ] {
        let plan = angular_plan("two-apps", file, &[]);
        assert!(selected_tests(&plan).is_empty(), "{plan}");
    }
}

#[test]
fn angular_test_default_configuration_and_explicit_configuration_pick_the_build() {
    let prod = angular_plan("ci-default", "src/tide.prod.ts", &[]);
    assert_eq!(selected_tests(&prod), vec!["src/gauge.spec.ts"], "{prod}");
    let dev = angular_plan("ci-default", "src/tide.dev.ts", &[]);
    assert!(selected_tests(&dev).is_empty(), "{dev}");
    let local = angular_plan(
        "ci-default",
        "src/tide.dev.ts",
        &["--configuration", "local"],
    );
    assert_eq!(selected_tests(&local), vec!["src/gauge.spec.ts"], "{local}");
    let local_prod = angular_plan(
        "ci-default",
        "src/tide.prod.ts",
        &["--configuration", "local"],
    );
    assert!(selected_tests(&local_prod).is_empty(), "{local_prod}");
}

#[test]
fn angular_unresolvable_build_keeps_possible_tests_and_warns() {
    let plan = angular_plan("no-development", "src/swell.prod.ts", &[]);
    assert_eq!(selected_tests(&plan), vec!["src/buoy.spec.ts"], "{plan}");
    assert_eq!(
        warning_types(&plan),
        vec!["angular-build-unresolved"],
        "{plan}"
    );
}

#[test]
fn angular_unreadable_manifest_warns_and_keeps_ordinary_selection() {
    let replaced = angular_plan("unreadable", "src/bay.alt.ts", &[]);
    assert!(selected_tests(&replaced).is_empty(), "{replaced}");
    assert_eq!(
        warning_types(&replaced),
        vec!["angular-config-unreadable"],
        "{replaced}"
    );
    let ordinary = angular_plan("unreadable", "src/bay.ts", &[]);
    assert_eq!(
        selected_tests(&ordinary),
        vec!["src/lagoon.spec.ts"],
        "{ordinary}"
    );
}

#[test]
fn angular_run_that_angular_does_not_start_gets_no_replacement() {
    let plan = angular_plan("karma-only", "src/coral.alt.ts", &[]);
    assert!(selected_tests(&plan).is_empty(), "{plan}");
}

#[test]
fn angular_project_without_replacements_changes_nothing() {
    let readme = angular_plan("plain", "README.md", &[]);
    assert!(selected_tests(&readme).is_empty(), "{readme}");
    assert!(warning_types(&readme).is_empty(), "{readme}");
    let ordinary = angular_plan("plain", "src/grain.ts", &[]);
    assert_eq!(
        selected_tests(&ordinary),
        vec!["src/sieve.spec.ts"],
        "{ordinary}"
    );
    let control = angular_plan("control", "src/flag.ts", &[]);
    assert_eq!(
        selected_tests(&control),
        vec!["src/pennant.spec.ts"],
        "{control}"
    );
}

#[test]
fn angular_deleted_replacement_file_selects_the_tests_that_build_with_it() {
    let root = angular_root("deleted");
    let output = run(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--diff",
        root.join("delete.diff").to_str().unwrap(),
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ]);
    let plan = json(&output);
    assert_eq!(selected_tests(&plan), vec!["src/gauge.spec.ts"], "{plan}");
    assert_eq!(
        plan["selected_tests"][0]["reasons"][0]["path"],
        serde_json::json!(["src/tide.prod.ts", "src/gauge.ts", "src/gauge.spec.ts"])
    );
}

#[test]
fn angular_impacted_checks_follow_the_same_replacements() {
    let root = angular_root("two-apps");
    let files = |changed: &str| -> Vec<String> {
        let output = run(&[
            "impacted-checks",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            changed,
            "--format",
            "json",
        ]);
        json(&output)["checks"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|check| check["files"].as_array().unwrap().clone())
            .map(|file| file.as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        files("apps/atlas/src/runtime.atlas.dev.ts"),
        vec!["apps/atlas/src/ledger.atlas.spec.ts"]
    );
    assert!(files("apps/atlas/src/runtime.atlas.prod.ts").is_empty());
}

#[test]
fn angular_dependents_edge_snapshot() {
    let root = angular_root("two-apps");
    let output = run(&[
        "dependents",
        "apps/atlas/src/runtime.atlas.prod.ts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    insta::assert_snapshot!(
        "angular_file_replacement_dependents",
        serde_json::to_string_pretty(&json(&output)).unwrap()
    );
}

#[test]
fn angular_same_name_workspaces_resolve_each_workspaces_own_build() {
    let plan = angular_plan("same-name-workspaces", "b/src/env.dev.ts", &[]);
    assert_eq!(selected_tests(&plan), vec!["b/src/app.spec.ts"], "{plan}");
    assert!(warning_types(&plan).is_empty(), "{plan}");
    let plan_a = angular_plan("same-name-workspaces", "a/src/env.ts", &[]);
    assert_eq!(
        selected_tests(&plan_a),
        vec!["a/src/app.spec.ts"],
        "{plan_a}"
    );
}

#[test]
fn angular_unreadable_manifest_reports_diagnostic_in_dependents_dependencies_and_check() {
    let root = angular_root("unreadable");
    for cmd in ["dependents", "dependencies"] {
        let target = if cmd == "dependents" {
            "src/bay.alt.ts"
        } else {
            "src/lagoon.ts"
        };
        let output = run(&[
            cmd,
            target,
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{cmd}: {output:?}");
        let value = json(&output);
        let diags = value["diagnostics"].as_array().unwrap();
        assert!(
            diags
                .iter()
                .any(|d| d["kind"] == "angular-config-unreadable" && d["config"] == "angular.json"),
            "{cmd}: {value}"
        );
    }
    let check_root = angular_root("unreadable-check");
    let output = run(&[
        "check",
        "--root",
        check_root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report = json(&output);
    let rules = report["rules"].as_array().unwrap();
    assert!(
        rules.iter().any(|item| {
            item["file"] == "angular.json"
                && item["rule"] == "forbidden-dependencies"
                && item["target"] == "unanalyzable"
        }),
        "{report}"
    );
}

#[test]
fn angular_json_replacement_is_followed_in_dependents_and_tests_plan() {
    let files = angular_dependents(
        "json-replacement",
        "src/config.dev.json",
        &["--relationship", "angular-file-replacement"],
    );
    assert_eq!(
        files,
        vec![(
            "src/service.ts".to_string(),
            vec!["angular-file-replacement".to_string()]
        )]
    );
    let plan = angular_plan("json-replacement", "src/config.dev.json", &[]);
    assert_eq!(selected_tests(&plan), vec!["src/service.spec.ts"], "{plan}");
}

#[test]
fn angular_symbol_dependents_follow_replacement_and_isolate_builds() {
    let used = angular_dependents("symbol-near-miss", "src/env.dev.ts#used", &[]);
    assert!(
        used.iter()
            .any(|(p, v)| p == "src/consumer.ts" && v == &["angular-file-replacement"]),
        "{used:?}"
    );
    assert!(
        used.iter().any(|(p, _)| p == "src/flags.prod.ts"),
        "{used:?}"
    );
    assert!(used.iter().all(|(p, _)| p != "src/audit.ts"), "{used:?}");
    assert!(
        used.iter().all(|(p, _)| p != "src/types_only.ts"),
        "{used:?}"
    );
    assert!(angular_dependents("symbol-near-miss", "src/env.dev.ts#unused", &[]).is_empty());
    assert!(angular_dependents("symbol-near-miss", "src/env.dev.ts#EnvShape", &[]).is_empty());
}

#[test]
fn angular_symbol_dependents_follow_barrels_and_namespace_readers() {
    let deps = angular_dependents("symbol-barrels", "src/env.dev.ts#used", &[]);
    for expected in [
        "src/barrel.ts",
        "src/barrel_user.ts",
        "src/star_barrel.ts",
        "src/star_user.ts",
        "src/ns_reader.ts",
    ] {
        assert!(
            deps.iter().any(|(p, _)| p == expected),
            "missing {expected} in {deps:?}"
        );
    }
}

#[test]
fn angular_deleted_replacement_with_unreadable_manifest_warns() {
    let root = angular_root("deleted-unreadable");
    let output = run(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--diff",
        root.join("delete.diff").to_str().unwrap(),
        "--full-suite-threshold",
        "off",
        "--format",
        "json",
    ]);
    let plan = json(&output);
    assert!(selected_tests(&plan).is_empty(), "{plan}");
    assert!(
        warning_types(&plan)
            .iter()
            .any(|t| t == "angular-config-unreadable"),
        "{plan}"
    );
}

#[test]
fn angular_forbidden_dependencies_check_follows_replacement_edges() {
    let root = angular_root("forbidden-check");
    let output = run(&[
        "check",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report = json(&output);
    let rules = report["rules"].as_array().unwrap();
    assert!(
        rules.iter().any(|f| {
            f["rule"] == "forbidden-dependencies"
                && f["file"] == "src/app.ts"
                && f["target"] == "src/secret.ts"
        }),
        "{report}"
    );
}
