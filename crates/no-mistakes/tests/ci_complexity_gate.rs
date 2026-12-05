use serde_yaml::Value;

fn patch_rule(rule: &str) -> Value {
    let config: Value =
        serde_yaml::from_str(include_str!("../../../.github/coverage-patch.yml")).unwrap();
    config["rules"]
        .as_sequence()
        .unwrap()
        .iter()
        .find(|entry| entry["rule"].as_str() == Some(rule))
        .unwrap_or_else(|| panic!("coverage-patch.yml has no {rule} rule"))
        .clone()
}

#[test]
fn crap_rule_caps_changed_rust_functions_at_30_by_diff_scope() {
    let options = &patch_rule("crap")["options"];
    assert_eq!(options["max"].as_u64(), Some(30));
    assert_eq!(options["scope"]["kind"].as_str(), Some("diff"));
    assert_eq!(
        options["baselineFile"].as_str(),
        Some(".crap-baseline.json")
    );
}

#[test]
fn complexity_rule_caps_uncovered_rust_files_at_30_with_a_baseline() {
    let options = &patch_rule("complexity")["options"];
    assert_eq!(options["max"].as_u64(), Some(30));
    assert_eq!(
        options["baselineFile"].as_str(),
        Some(".complexity-baseline.json")
    );
}

#[test]
fn ci_workflow_neither_installs_nor_runs_cargo_crap() {
    let workflow = include_str!("../../../.github/workflows/ci.yml");
    assert!(
        !workflow.contains("cargo-crap"),
        "ci.yml installs cargo-crap"
    );
    assert!(!workflow.contains("cargo crap"), "ci.yml runs cargo crap");
}
