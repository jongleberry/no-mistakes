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

#[test]
fn duplication_suppression_json_matches_snapshot() {
    let root = rules_path("duplication", "fixture", "suppression");
    let result = assert_saved_fixture_report(
        "duplication_suppression",
        &[
            ("audit", root.clone(), root.join(".no-mistakes.yml")),
            ("line", root.clone(), root.join("line.yml")),
        ],
        &[],
        &["--include-suppressed"],
    );
    let report = &result["audit"]["report"];
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["rule"], "unused-disable-directive");
    assert_eq!(findings[0]["file"], "src/unused.ts");
    let suppressed = report["suppressed"].as_array().unwrap();
    assert_eq!(suppressed.len(), 1);
    assert_eq!(suppressed[0]["rule"], "duplication");
    assert_eq!(suppressed[0]["file"], "src/a-visible.ts");
    assert_eq!(suppressed[0]["sourceFile"], "src/z-suppressed.ts");

    let line_report = &result["line"]["report"];
    assert!(line_report["rules"].as_array().unwrap().is_empty());
    let line_suppressed = line_report["suppressed"].as_array().unwrap();
    assert_eq!(line_suppressed.len(), 2);
    let kinds = line_suppressed
        .iter()
        .map(|finding| finding["directive"]["kind"].as_str().unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(kinds, ["line", "nextLine"].into_iter().collect());
}
