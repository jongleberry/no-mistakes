// no-mistakes-disable-file test-correspondence: exercises the compiled CLI across query boundaries
use crate::common::{run, stdout};
use serde_json::{json, Value};

fn report(args: &[&str], exit: i32) -> Value {
    fixture_report("recall", args, exit)
}

fn fixture_report(name: &str, args: &[&str], exit: i32) -> Value {
    let root = crate::saved_fixture::materialize("tsconfig/lumora", name);
    let mut command = args.to_vec();
    command.extend(["--root", root.path().to_str().unwrap()]);
    let output = run(&command);
    assert_eq!(
        output.status.code(),
        Some(exit),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn lumora_check_reports_only_the_unresolved_suffix() {
    let check = report(&["resolve-check", "prism.ts", "--json"], 1);
    assert_eq!(check["unresolved"], json!(["./shimmer.css"]));
    assert_eq!(check["imports"][1]["resolved"], "glow.json");
}

#[test]
fn lumora_only_confirmed_edges_enter_dependency_queries() {
    for (file, kind) in [("shimmer.css.js", "import"), ("glow.json", "type-import")] {
        let query = ["dependents", file, "--format", "json"];
        assert_eq!(report(&query, 0)["files"], json!([]));
        let mut explicit = query.to_vec();
        explicit.extend(["--tsconfig", "explicit.json"]);
        let result = report(&explicit, 0);
        assert_eq!(result["files"][0]["path"], "prism.ts");
        assert_eq!(result["files"][0]["via"], json!([kind]));
    }
    let graph = report(&["dependencies", "prism.ts", "--format", "json"], 0);
    assert_eq!(graph["files"], json!([]));
}

#[test]
fn lumora_plans_follow_possible_edges_until_the_child_settles_them() {
    for file in ["shimmer.css.js", "glow.json"] {
        let query = [
            "tests",
            "plan", "vitest",
            "--full-suite-threshold=off",
            "--changed-file",
            file,
            "--format",
            "json",
        ];
        let plan = report(&query, 0);
        assert_eq!(plan["fallback_triggered"], false);
        assert_eq!(plan["selected_tests"][0]["test_file"], "prism.test.ts");
        assert_eq!(plan["warnings"][0]["type"], "tsconfig-invalid-extends");
        assert!(!plan["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["type"] == "source-parse-error" && warning["file"] == "tsconfig.json"
        }));
        let mut forced = query.to_vec();
        forced.extend(["--tsconfig", "node.json"]);
        // Node16 settles suffix lookup but the base can still enable JSON.
        let node = report(&forced, 0);
        assert_eq!(
            node["selected_tests"].as_array().unwrap().is_empty(),
            file == "shimmer.css.js"
        );
        *forced.last_mut().unwrap() = "off.json";
        let off = report(&forced, 0);
        assert_eq!(
            off["selected_tests"].as_array().unwrap().is_empty(),
            file == "glow.json"
        );
    }
}

#[test]
fn lumora_symbol_impact_follows_a_possible_suffix_reader() {
    let plan = report(
        &[
            "tests",
            "impact",
            "--symbols",
            "shimmer.css.js#default",
            "--format",
            "json",
        ],
        0,
    );
    assert_eq!(plan["selected_tests"][0]["test_file"], "prism.test.ts");
}

#[test]
fn lumora_scoped_plan_reaches_dependencies_beyond_a_possible_import() {
    let plan = fixture_report(
        "scoped",
        &[
            "tests",
            "plan", "vitest",
            "--full-suite-threshold=off",
            "--changed-file",
            "leaf.ts",
            "--format",
            "json",
        ],
        0,
    );
    assert_eq!(plan["inventory"]["scope"], "projects");
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(plan["selected_tests"][0]["test_file"], "prism.test.ts");
}

#[test]
fn lumora_deleted_suffix_still_reaches_the_importing_test() {
    let diff = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/tsconfig/lumora/deleted/removed.diff"
    );
    let plan = fixture_report(
        "deleted",
        &[
            "tests", "plan", "vitest", "--full-suite-threshold=off", "--diff", diff, "--format", "json",
        ],
        0,
    );
    assert_eq!(plan["selected_tests"][0]["test_file"], "prism.test.ts");
}

fn assert_reader(fixture: &str, file: &str, options: &[&str], selected: bool) {
    let mut args = vec!["tests", "plan", "vitest", "--full-suite-threshold=off", "--changed-file", file, "--json"];
    args.extend_from_slice(options);
    let plan = fixture_report(fixture, &args, 0);
    assert_eq!(plan["fallback_triggered"], false);
    if selected {
        assert_eq!(
            plan["selected_tests"][0]["test_file"], "prism.test.ts",
            "{plan}"
        );
    } else {
        assert_eq!(plan["selected_tests"], json!([]), "{file} {options:?}");
    }
}

#[test]
fn lumora_only_a_later_json_opt_out_is_final() {
    assert_reader("ordered", "glow.json", &[], true);
    for (config, selected) in [
        ("nested.json", true),
        ("child.json", false),
        ("later.json", false),
    ] {
        assert_reader("ordered", "glow.json", &["--tsconfig", config], selected);
    }
    let check = fixture_report("ordered", &["resolve-check", "prism.ts", "--json"], 0);
    assert_eq!(check["imports"][0]["resolved"], "glow.json");
    let graph = fixture_report("ordered", &["dependencies", "prism.ts", "--json"], 0);
    assert_eq!(graph["files"], json!([]));
}

#[test]
fn lumora_possible_suffix_prefers_literal_then_stripped() {
    for file in [
        "hash#utils.css.js",
        "ray.css#blue.css.js",
        "mist.css.js",
        "beam.css.js",
    ] {
        assert_reader("fragment", file, &[], true);
    }
    assert_reader("fragment", "ray.css.js", &[], false);
    let check = fixture_report("fragment", &["resolve-check", "prism.ts", "--json"], 1);
    assert_eq!(
        check["unresolved"],
        json!([
            "./hash#utils.css",
            "./ray.css#blue.css",
            "./mist.css#blue",
            "./beam.css?raw"
        ])
    );
    let graph = fixture_report("fragment", &["dependencies", "prism.ts", "--json"], 0);
    assert_eq!(graph["files"], json!([]));
}

#[test]
fn lumora_missing_base_can_enable_json_with_fixed_node_resolution() {
    assert_reader("fixed", "glow.json", &[], true);
    let check = fixture_report("fixed", &["resolve-check", "prism.ts", "--json"], 0);
    assert_eq!(check["imports"][0]["resolved"], "glow.json");
    let graph = fixture_report("fixed", &["dependencies", "prism.ts", "--json"], 0);
    assert_eq!(graph["files"], json!([]));
}

#[test]
fn lumora_literal_suffix_can_precede_a_confirmed_stripped_asset() {
    assert_reader("overlap", "ray.css#blue.css.js", &[], true);
    assert_reader("overlap", "ray.css", &[], true);
    let check = fixture_report("overlap", &["resolve-check", "prism.ts", "--json"], 0);
    assert_eq!(check["imports"][0]["resolved"], "ray.css");
    let graph = fixture_report("overlap", &["dependencies", "prism.ts", "--json"], 0);
    assert_eq!(
        graph["files"],
        json!([{"path": "ray.css", "depth": 1, "via": ["asset"]}])
    );
}

#[test]
fn unresolved_pnp_preset_explains_archive_limit_without_running_the_loader() {
    let root = crate::saved_fixture::materialize("tsconfig/lumora", "pnp");
    let output = run(&[
        "dependents",
        "index.ts",
        "--root",
        root.path().to_str().unwrap(),
        "--format",
        "json",
    ]);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let diagnostic = &report["diagnostics"][0];
    assert_eq!(diagnostic["kind"], "invalid-extends");
    let warning = String::from_utf8(output.stderr).unwrap();
    for message in [warning.as_str(), diagnostic["detail"].as_str().unwrap()] {
        assert!(message.contains("cannot read Yarn PnP archives"), "{message}");
        assert!(!message.contains("not installed"), "{message}");
    }
}
