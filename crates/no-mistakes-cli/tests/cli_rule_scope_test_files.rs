//! The scope of one rule entry must not decide which files other commands treat
//! as tests (#8789).

use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

const DISCOVERED: &str = ".no-mistakes.yml";
const REFERENCE: &str = ".no-mistakes-repository.yml";
/// Rule entries that select files of `apps/api` in every way an entry can.
const SCOPED: [&str; 3] = [
    DISCOVERED,
    ".no-mistakes-include.yml",
    ".no-mistakes-tests.yml",
];

fn output(config: &str, args: &[&str]) -> String {
    // Not every command takes `--config`, so each case gets its own copy.
    let copy = crate::saved_fixture::materialize_path(&fixture("rule-scope-test-files"));
    let root = copy.path();
    if config != DISCOVERED {
        std::fs::copy(root.join(config), root.join(DISCOVERED)).unwrap();
    }
    let mut args = args.to_vec();
    args.extend(["--root", root.to_str().unwrap()]);
    let output = run(&args);
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    stdout(&output)
}

/// The output with the reference entry, after checking that every scoped entry
/// prints the same.
fn same_for_every_scope(args: &[&str]) -> String {
    let expected = output(REFERENCE, args);
    for config in SCOPED {
        assert_eq!(output(config, args), expected, "{config}: {args:?}");
    }
    expected
}

#[test]
fn rule_scope_keeps_the_tests_plan() {
    let plan = same_for_every_scope(&[
        "tests",
        "plan",
        "vitest",
        "--full-suite-threshold=off",
        "--changed-file",
        "apps/api/src/app.ts",
        "--json",
    ]);
    let plan: Value = serde_json::from_str(&plan).unwrap();
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 1, "{plan}");
    assert_eq!(selected[0]["test_file"], "apps/web/src/client.test.ts");
    assert_eq!(plan["fallback_triggered"], false);
}

#[test]
fn rule_scope_keeps_impacted_checks() {
    let report =
        same_for_every_scope(&["impacted-checks", "apps/api/src/app.ts", "--format", "json"]);
    let report: Value = serde_json::from_str(&report).unwrap();
    assert_eq!(report["checks"].as_array().unwrap().len(), 1, "{report}");
}

#[test]
fn rule_scope_keeps_dependents() {
    let paths = same_for_every_scope(&["dependents", "apps/api/src/app.ts", "--format", "paths"]);
    let mut paths = paths.lines().collect::<Vec<_>>();
    paths.sort_unstable();
    assert_eq!(
        paths,
        ["apps/web/src/client.test.ts", "apps/web/src/client.ts"]
    );
}

#[test]
fn rule_scope_keeps_server_routes() {
    let routes = same_for_every_scope(&["server", "routes", "--format", "json"]);
    let routes: Value = serde_json::from_str(&routes).unwrap();
    let routes = routes.as_array().unwrap();
    assert_eq!(routes.len(), 1, "{routes:?}");
    assert_eq!(routes[0]["file"], json!("apps/api/src/app.ts"));
}
