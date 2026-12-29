//! Which broken configs `dependents`, `related` and `tests plan` report: those
//! above a file that a lost alias could have hidden from the target.

use super::cli_workspace_tsconfig::{
    dependents, nested_discovery_fixture_root, paths, vitest_plan_for_change,
};
use serde_json::Value;

/// `relative` is not here: its .js specifiers resolve to TypeScript sources. `alias` lost
/// the alias that links it to the target. A built-in such as `node:path` can be
/// an alias as well, and a file that does not parse proves nothing.
// The missing literal in suffix may need bundler resolution to find dew.css.js.
const REPORTED: [&str; 7] = [
    "actual", "alias", "builtin", "glob", "required", "suffix", "unparsed",
];

fn broken_folders(problems: &Value, text: &str) -> Vec<String> {
    let mut folders = problems
        .as_array()
        .unwrap()
        .iter()
        .filter(|problem| {
            problem["kind"] != "source-parse-error" && problem["type"] != "source-parse-error"
        })
        .map(|problem| {
            let config = problem[text].as_str().unwrap().replace('\\', "/");
            let (before, _) = config
                .split_once("/tsconfig.json")
                .or_else(|| config.split_once("/missing.json"))
                .unwrap();
            before.rsplit('/').next().unwrap().to_owned()
        })
        .collect::<Vec<_>>();
    folders.sort();
    folders
}

#[test]
fn a_dependents_query_reports_a_broken_config_only_above_a_file_that_can_read_it() {
    let root = nested_discovery_fixture_root("scan-config-use");
    let report = dependents(&root, "src/shape.ts");
    let importers = paths(&report);
    assert!(importers.contains(&"relative/area.ts"), "{report:#?}");
    // This importer is missing, which only the warning says.
    assert!(!importers.contains(&"alias/area.ts"), "{report:#?}");
    assert!(report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| { row["kind"] == "source-parse-error" && row["file"] == "unparsed/area.ts" }));
    assert_eq!(
        broken_folders(&report["diagnostics"], "config"),
        REPORTED,
        "{report:#?}"
    );
}

#[test]
fn a_vitest_plan_reports_a_broken_config_only_above_a_file_that_can_read_it() {
    let root = nested_discovery_fixture_root("scan-config-use");
    let plan = vitest_plan_for_change(&root, "src/shape.ts");
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "relative/area.test.ts",
        "{plan:#?}"
    );
    assert!(plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| { row["type"] == "source-parse-error" && row["file"] == "unparsed/area.ts" }));
    assert_eq!(
        broken_folders(&plan["warnings"], "message"),
        REPORTED,
        "{plan:#?}"
    );
}

#[test]
fn a_plan_reports_the_config_of_a_caller_that_lends_its_require() {
    // `web/area.test.ts` imports only relative paths, but the helper it calls
    // loads `@shape` with the config of `web`.
    let root = nested_discovery_fixture_root("scan-config-use-injected");
    let plan = vitest_plan_for_change(&root, "src/shape.ts");
    assert_eq!(plan["selected_tests"], serde_json::json!([]), "{plan:#?}");
    assert_eq!(
        broken_folders(&plan["warnings"], "message"),
        ["web"],
        "{plan:#?}"
    );
    // A dependents walk does not follow such a call under any config.
    let report = dependents(&root, "src/shape.ts");
    assert_eq!(report["diagnostics"], serde_json::json!([]), "{report:#?}");
}

#[test]
fn ignored_literal_asset_keeps_precedence_over_bundler_suffix() {
    let root = super::gitignore_fixture::materialize("bundler-literal");
    let report = dependents(root.path(), "cloud.css.js");
    assert!(paths(&report).is_empty(), "{report:#?}");
}
