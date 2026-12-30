use super::common::{fixture, run, stdout};
use serde_json::Value;

fn report(name: &str, args: &[&str]) -> Value {
    let root = fixture(name);
    let mut command = args.to_vec();
    command.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
    let output = run(&command);
    serde_json::from_str(&stdout(&output)).unwrap_or_else(|_| panic!("{output:?}"))
}

#[test]
fn review_8908_local_bun_shell() {
    for (query, file, target) in [
        ("dependencies", "index.ts", "task.ts"),
        ("dependents", "task.ts", "index.ts"),
    ] {
        let result = report("review-76", &[query, file, "--relationship", "process"]);
        assert_eq!(
            result["files"],
            serde_json::json!([{"path":target,"depth":1,"via":["process"]}]),
            "{result}"
        );
    }
}

#[test]
fn review_8908_runtime_exports() {
    let result = report("review-257", &["resolve-check", "app/index.ts"]);
    assert_eq!(result["unresolved"], serde_json::json!(["pkg/sub"]));
    let legacy = report(
        "review-257",
        &[
            "resolve-check",
            "app/index.ts",
            "--tsconfig",
            "tsconfig.legacy.json",
        ],
    );
    assert_eq!(legacy["allResolve"], true, "{legacy}");
}

#[test]
fn review_8908_cargo_override_reference() {
    let result = report("review-241", &["call-sites", "lib/src/lib.rs", "work"]);
    let sites = result["callSites"].as_array().unwrap();
    assert_eq!(sites.len(), 1, "{result}");
    assert_eq!(sites[0]["file"], "app/src/lib.rs");
    assert_eq!(sites[0]["referenceOnly"], true);
}

#[test]
fn review_8908_jest_root_dir() {
    let result = report("review-163", &["tests", "impact", "login.ts"]);
    let selected = result["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 1, "{result}");
    assert_eq!(selected[0]["test_file"], "tests/login.check.ts");
}
