use super::{run, stdout, PathBuf};
use serde_json::Value;

fn report(config: &str, args: Vec<&str>) -> Value {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/vitest-grouped");
    let config = format!("{config}.yml");
    let common = [
        "--root",
        root.to_str().unwrap(),
        "--config",
        &config,
        "--format",
        "json",
    ];
    let output = run(&args.into_iter().chain(common).collect::<Vec<_>>());
    serde_json::from_str(&stdout(&output)).unwrap_or_else(|_| panic!("{output:?}"))
}

#[test]
fn vitest_grouped_globs_map_and_plan_the_same_owners() {
    for (config, owners) in [("one", vec!["local"]), ("two", vec!["blue", "red"])] {
        let mapping = report(config, vec!["check"]);
        assert!(mapping.get("incomplete").is_none(), "{mapping}");
        let rules = mapping["rules"].as_array().unwrap();
        if config == "one" {
            assert!(rules.is_empty(), "{rules:?}");
        } else {
            assert_eq!(rules.len(), 1);
            assert_eq!(rules[0]["target"], "red,blue");
        }
        let plan = plan(config);
        assert_eq!(plan["warnings"], serde_json::json!([]));
        let targets = plan["selected_tests"][0]["targets"].as_array().unwrap();
        assert_eq!(
            targets
                .iter()
                .map(|target| target["project"].as_str().unwrap())
                .collect::<Vec<_>>(),
            owners
        );
    }
}

fn plan(config: &str) -> Value {
    report(
        config,
        vec![
            "tests",
            "plan",
            "vitest",
            "--changed-file",
            "src/lantern.test.ts",
            "--full-suite-threshold",
            "100",
        ],
    )
}

#[test]
fn vitest_grouped_globs_report_unreadable_patterns() {
    let mapping = report("unknown", vec!["check"]);
    assert_eq!(
        mapping["incomplete"][0]["consumer"],
        "vitest-project-mapping"
    );
    assert_eq!(mapping["rules"], serde_json::json!([]));
    assert!(plan("unknown")["warnings"]
        .to_string()
        .contains("incomplete"));
}
