use super::{run, stdout, PathBuf};
use serde_json::Value;

fn report(config: &str, args: Vec<&str>) -> Value {
    fixture_report("vitest-grouped", config, args)
}

fn boundaries(config: &str, args: Vec<&str>) -> Value {
    fixture_report("vitest-boundaries", config, args)
}

fn fixture_report(name: &str, config: &str, args: Vec<&str>) -> Value {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(name);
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
            insta::assert_snapshot!(
                "vitest_grouped_mapping",
                serde_json::to_string_pretty(&mapping).unwrap()
            );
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

#[test]
fn vitest_boundaries_map_plan_and_check_literal_directories() {
    let file = "packages/(web)/src/local.case.ts";
    let checked = boundaries("literal", vec!["check"]);
    let rules = checked["rules"].as_array().unwrap();
    assert!(
        rules
            .iter()
            .all(|rule| rule["rule"] == "vitest-ci-path-coverage"),
        "{checked}"
    );
    assert!(rules.iter().any(|rule| rule["target"] == file), "{checked}");
    let plan = boundaries(
        "literal",
        vec![
            "tests",
            "plan",
            "vitest",
            "--changed-file",
            file,
            "--full-suite-threshold",
            "100",
        ],
    );
    assert_eq!(
        plan["selected_tests"][0]["targets"][0]["project"], "web",
        "{plan}"
    );
}

#[test]
fn vitest_boundaries_check_nested_files_and_recursive_witnesses() {
    let flat = boundaries("flat", vec!["check"]);
    assert_eq!(flat["rules"][0]["file"], "src/a/b.test.ts");
    for (config, suffix, count) in [("group", "spec.ts", 2), ("at", "test.ts", 1)] {
        let report = boundaries(config, vec!["check"]);
        let rules = report["rules"].as_array().unwrap();
        assert_eq!(rules.len(), count, "{report}");
        let witness =
            format!("src/__no_mistakes_witness__/nested/__no_mistakes_witness__.{suffix}");
        assert!(
            rules.iter().any(|rule| rule["target"] == witness),
            "{report}"
        );
        if config == "group" {
            insta::assert_snapshot!(
                "vitest_grouped_ci",
                serde_json::to_string_pretty(&report).unwrap()
            );
            assert!(rules.iter().any(|rule| rule["target"] == "src/a/b.test.ts"));
        }
    }
}

#[test]
fn vitest_grouped_globs_report_undetermined_ci_coverage() {
    let report = boundaries("uncertain", vec!["check"]);
    insta::assert_snapshot!(
        "vitest_grouped_uncertain_ci",
        serde_json::to_string_pretty(&report).unwrap()
    );
}
