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
            "plan",
            "vitest",
            "--changed-file",
            file,
            "--format",
            "json",
        ];
        let plan = report(&query, 0);
        assert_eq!(plan["fallback_triggered"], false);
        assert_eq!(plan["selected_tests"][0]["test_file"], "prism.test.ts");
        assert_eq!(plan["warnings"][0]["type"], "tsconfig-invalid-extends");
        let mut forced = query.to_vec();
        forced.extend(["--tsconfig", "node.json"]);
        assert_eq!(report(&forced, 0)["selected_tests"], json!([]));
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
            "plan",
            "vitest",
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
            "tests", "plan", "vitest", "--diff", diff, "--format", "json",
        ],
        0,
    );
    assert_eq!(plan["selected_tests"][0]["test_file"], "prism.test.ts");
}
