use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

const RULE: &str = no_mistakes::codebase::rules::postgres_sql_statement_policy::RULE_ID;

#[test]
fn postgres_sql_statement_policy_scenario_manifests() {
    assert_eq!(RULE, "postgres-sql-statement-policy");
    let root = rules_path(RULE, "fixture", "scenario-manifest");
    let cases = [
        "known",
        "unknown",
        "missing",
        "union",
        "computed",
        "mutated",
        "spread",
        "reexport",
        "bad-id",
        "broken",
        "missing-file",
        "unproven",
        "both",
        "shared",
    ];
    let reports = assert_saved_fixture_report(
        "postgres_sql_statement_policy_scenario_manifests",
        &cases.map(|name| (name, root.clone(), root.join(format!("{name}.yml")))),
        &[],
        &[],
    );
    assert_eq!(reports["known"]["exitCode"], 0);
    assert!(reports["known"]["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(reports["unknown"]["exitCode"], 1);
    assert!(reports["unknown"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["target"] == "plan-evidence"
            && finding["message"]
                .as_str()
                .unwrap()
                .contains("plan scenario `other`")));
    let missing = reports["missing"]["report"]["rules"].as_array().unwrap();
    assert_eq!(missing.len(), 2);
    assert!(missing
        .iter()
        .all(|finding| finding["target"] == "plan-evidence"
            && finding["message"]
                .as_str()
                .unwrap()
                .contains("/* plan-scenario:")));
    let union = reports["union"]["report"]["rules"].as_array().unwrap();
    assert_eq!(union.len(), 2);
    assert!(union.iter().any(|finding| finding["message"]
        .as_str()
        .unwrap()
        .contains("plan scenario `gamma`")));
    assert!(union
        .iter()
        .any(|finding| finding["message"].as_str().unwrap().contains("leading")));
    for (name, file) in [
        ("computed", "computed-ids.mts"),
        ("mutated", "mutated-ids.mts"),
        ("spread", "spread-ids.mts"),
        ("reexport", "reexport-ids.mts"),
    ] {
        let message = incomplete_message(&reports[name]);
        assert!(message.contains(file), "{message}");
        assert!(
            message.contains("binding EXPLAIN_SCENARIO_IDS"),
            "{message}"
        );
        assert!(
            message.contains("not a static array of string literals"),
            "{message}"
        );
    }
    let bad = incomplete_message(&reports["bad-id"]);
    assert!(bad.contains("bad id"), "{bad}");
    assert!(bad.contains("bad-id.mts"), "{bad}");
    assert!(bad.contains("EXPLAIN_SCENARIO_IDS"), "{bad}");
    assert!(incomplete_message(&reports["broken"]).contains("failed to parse broken.mts"));
    assert!(incomplete_message(&reports["missing-file"]).contains("cannot read not-there.mts"));
    let unproven = reports["unproven"]["report"]["rules"].as_array().unwrap();
    assert!(unproven.iter().any(|finding| finding["message"]
        .as_str()
        .unwrap()
        .contains("cannot be verified")));
    let both = reports["both"]["report"]["rules"].as_array().unwrap();
    assert_eq!(both.len(), 2, "{both:?}");
    assert!(both.iter().any(|finding| finding["message"]
        .as_str()
        .unwrap()
        .contains("embeddedScenarios")));
    assert!(both.iter().any(|finding| finding["message"]
        .as_str()
        .unwrap()
        .contains("scenarioManifests")));
    assert!(both
        .iter()
        .all(|finding| finding["target"] == "plan-evidence"));
    let shared = reports["shared"]["report"]["rules"].as_array().unwrap();
    assert_eq!(shared.len(), 2, "{shared:?}");
    assert!(shared.iter().any(|finding| finding["message"]
        .as_str()
        .unwrap()
        .contains("plan scenario `alpha`")));
    assert!(shared.iter().any(|finding| finding["message"]
        .as_str()
        .unwrap()
        .contains("plan scenario `beta`")));
}

fn incomplete_message(report: &serde_json::Value) -> String {
    assert_eq!(report["exitCode"], 1);
    assert!(report["report"]["rules"].as_array().unwrap().is_empty());
    let incomplete = report["report"]["incomplete"].as_array().unwrap();
    assert_eq!(incomplete.len(), 1);
    assert_eq!(incomplete[0]["consumer"], RULE);
    incomplete[0]["message"].as_str().unwrap().to_owned()
}
