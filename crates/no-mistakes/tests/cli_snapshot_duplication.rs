use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn duplication_json_matches_snapshot() {
    let root = rules_path("duplication", "fixture", "project");
    let gapped = rules_path("duplication", "fixture", "gapped");
    let result = assert_saved_fixture_report(
        "duplication",
        &[
            ("project", root.clone(), root.join(".no-mistakes.yml")),
            ("folder", root.clone(), root.join("folder.yml")),
            ("baseline", root.clone(), root.join("baseline.yml")),
            ("gapped", gapped.clone(), gapped.join(".no-mistakes.yml")),
            ("strict", gapped.clone(), gapped.join("strict.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(result["folder"]["exitCode"], 0);
    assert_eq!(result["baseline"]["exitCode"], 0);
    assert_eq!(result["strict"]["exitCode"], 1);
    assert_eq!(result["gapped"]["exitCode"], 1);
    let strict = result["strict"]["report"]["rules"].as_array().unwrap();
    assert!(strict
        .iter()
        .all(|finding| finding["message"].as_str().unwrap().contains("100.0%")));
    let findings = result["project"]["report"]["rules"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|finding| finding["rule"] == "duplication"));
}
