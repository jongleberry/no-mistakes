use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

const RULE: &str = "postgres-required-predicates";

#[test]
fn postgres_required_predicates_contained_reads_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "contained-reads");
    let options = rules_path(RULE, "fixture", "executor-option-properties");
    let cases = [
        ("on", root.clone(), root.join("on.yml")),
        ("unsupported", root.clone(), root.join("unsupported.yml")),
        (
            "executor-option-properties",
            options.clone(),
            options.join("rejected.yml"),
        ),
        (
            "executor-option-properties-control",
            options.clone(),
            options.join("control.yml"),
        ),
    ];
    let reports = assert_saved_fixture_report(
        "postgres_required_predicates_contained_reads",
        &cases,
        &[],
        &[],
    );
    let rules = |name: &str| reports[name]["report"]["rules"].as_array().unwrap();
    let sites = |name: &str| {
        let mut sites = rules(name)
            .iter()
            .map(|rule| {
                format!(
                    "{}:{}",
                    rule["file"].as_str().unwrap(),
                    rule["line"].as_u64().unwrap()
                )
            })
            .collect::<Vec<_>>();
        sites.sort();
        sites
    };
    assert_eq!(
        sites("on"),
        [
            "missing.sql:1",
            "missing.sql:2",
            "missing.sql:3",
            "missing.sql:4",
            "missing.sql:5",
            "src/embedded.ts:12",
            "src/embedded.ts:16",
            "src/embedded.ts:4",
            "src/embedded.ts:8",
        ]
    );
    assert_eq!(
        reports["unsupported"]["report"]["advisories"],
        serde_json::json!([])
    );
    assert!(rules("unsupported")
        .iter()
        .all(|rule| rule["target"] == "unanalyzable"));
    assert_eq!(
        sites("unsupported"),
        [
            "unsupported-cursor.sql:1",
            "unsupported.sql:2",
            "unsupported.sql:3",
            "unsupported.sql:4",
            "unsupported.sql:5"
        ]
    );
    assert_eq!(reports["executor-option-properties"]["exitCode"], 2);
    assert!(reports["executor-option-properties"]["stderr"]
        .as_str()
        .unwrap()
        .contains("option executorOptionProperties: unsupported"));
    assert_eq!(reports["executor-option-properties-control"]["exitCode"], 1);
    assert_eq!(
        sites("executor-option-properties-control"),
        ["src/app.ts:4"]
    );
}
