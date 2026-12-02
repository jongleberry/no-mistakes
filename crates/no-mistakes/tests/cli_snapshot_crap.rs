use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn crap_json_matches_snapshot() {
    let root = rules_path("crap", "fixture", "project");
    let result = assert_saved_fixture_report(
        "crap",
        &[
            ("project", root.clone(), root.join(".no-mistakes.yml")),
            ("file", root.clone(), root.join("file.yml")),
            ("missing", root.clone(), root.join("missing.yml")),
            (
                "invalid-baseline",
                root.clone(),
                root.join("invalid-baseline.yml"),
            ),
            (
                "malformed-baseline",
                root.clone(),
                root.join("malformed-baseline.yml"),
            ),
            (
                "missing-scope-path",
                root.clone(),
                root.join("missing-scope-path.yml"),
            ),
            (
                "stale-custom-message",
                root.clone(),
                root.join("stale-custom-message.yml"),
            ),
        ],
        &[],
        &[],
    );
    let project = &result["project"];
    assert_eq!(project["exitCode"], 1, "{project}");
    let findings = project["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{project}");
    assert_eq!(findings[0]["target"], "deliveryFee");
    assert_eq!(result["file"]["exitCode"], 0);
    assert_eq!(result["missing"]["exitCode"], 0);
    let invalid = &result["invalid-baseline"];
    assert_eq!(invalid["exitCode"], 1, "{invalid}");
    let findings = invalid["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{invalid}");
    assert!(findings
        .iter()
        .any(|finding| finding["file"] == "invalid-baseline.json"
            && finding["target"] == "invalid-baseline"
            && finding["message"]
                .as_str()
                .unwrap()
                .contains("unsupported baseline version")));
    assert!(findings
        .iter()
        .any(|finding| finding["target"] == "deliveryFee"));
    let malformed = &result["malformed-baseline"];
    assert_eq!(malformed["exitCode"], 1, "{malformed}");
    let findings = malformed["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{malformed}");
    assert!(findings
        .iter()
        .any(|finding| finding["file"] == "malformed-baseline.json"
            && finding["target"] == "invalid-baseline"
            && finding["message"]
                .as_str()
                .unwrap()
                .contains("invalid baseline contents")));
    assert!(findings
        .iter()
        .any(|finding| finding["target"] == "deliveryFee"));
    let missing_scope = &result["missing-scope-path"];
    assert_eq!(missing_scope["exitCode"], 1);
    let findings = missing_scope["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["file"], "src/absent.ts");
    assert_eq!(findings[0]["target"], "unanalyzable");
    let stale = &result["stale-custom-message"];
    assert_eq!(stale["exitCode"], 1, "{stale}");
    let findings = stale["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{stale}");
    assert!(findings.iter().all(|finding| {
        finding["file"] == "stale-baseline.json"
            && finding["line"] == 1
            && finding["target"] == "stale-baseline"
            && finding["message"]
                .as_str()
                .unwrap()
                .starts_with("Keep CRAP baselines current.: stale baseline entry for ")
    }));
    assert_ne!(findings[0]["message"], findings[1]["message"]);
}
