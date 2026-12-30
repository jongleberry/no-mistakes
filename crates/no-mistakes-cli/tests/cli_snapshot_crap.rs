use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn crap_json_matches_snapshot() {
    let root = rules_path("crap", "fixture", "project");
    let native = rules_path("crap", "fixture", "native");
    let result = assert_saved_fixture_report(
        "crap",
        &[
            ("native", native.clone(), native.join(".no-mistakes.yml")),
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
    assert_eq!(findings[0]["file"], "missing-scope-path.yml");
    assert_eq!(findings[0]["line"], 15);
    assert_eq!(findings[0]["target"], "unanalyzable");
    let stale = &result["stale-custom-message"];
    assert_eq!(stale["exitCode"], 1, "{stale}");
    let findings = stale["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{stale}");
    assert!(findings.iter().all(|finding| {
        finding["file"] == "stale-baseline.json"
            && finding["target"] == "stale-baseline"
            && finding["message"]
                .as_str()
                .unwrap()
                .starts_with("Keep CRAP baselines current. stale baseline entry for ")
    }));
    assert_ne!(findings[0]["message"], findings[1]["message"]);
}

#[cfg(unix)]
#[test]
fn crap_accepts_inventory_visible_outside_lcov_symlink_with_another_shard() {
    let root = rules_path("crap", "fixture", "symlink-lcov/project");
    for jobs in ["1", "2"] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["--jobs", jobs, "check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(root.join(".no-mistakes.yml"))
            .args(["--format", "json"])
            .output()
            .unwrap();
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(output.status.code(), Some(0), "{report}");
        assert_eq!(report["rules"].as_array().unwrap().len(), 0, "{report}");
        let control = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["--jobs", jobs, "check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(root.join("one-shard.yml"))
            .args(["--format", "json"])
            .output()
            .unwrap();
        let control_report: serde_json::Value = serde_json::from_slice(&control.stdout).unwrap();
        assert_eq!(control.status.code(), Some(1), "{control_report}");
        let findings = control_report["rules"].as_array().unwrap();
        assert_eq!(findings.len(), 1, "{control_report}");
        assert_eq!(findings[0]["target"], "price");
    }
}

#[test]
fn crap_reports_absent_input_once_but_keeps_partial_shard_policy() {
    let root = rules_path("crap", "fixture", "no-input");
    let result = assert_saved_fixture_report(
        "crap-input",
        &[
            ("none", root.clone(), root.join(".no-mistakes.yml")),
            ("empty", root.clone(), root.join("empty.yml")),
            ("partial", root.clone(), root.join("partial.yml")),
            ("valid", root.clone(), root.join("valid.yml")),
        ],
        &[],
        &[],
    );
    let findings = |key: &str| result[key]["report"]["rules"].as_array().unwrap();
    for key in ["none", "empty"] {
        assert_eq!(findings(key).len(), 1);
        assert_eq!(findings(key)[0]["target"], "unanalyzable");
        assert!(findings(key)[0]["message"]
            .as_str()
            .unwrap()
            .contains("lcovFiles"));
    }
    assert_eq!(findings("partial").len(), 2);
    assert_eq!(findings("valid").len(), 1);
    assert_eq!(findings("valid")[0]["target"], "two");
}

#[test]
fn crap_generated_source_opt_in() {
    let root = rules_path("crap", "fixture", "generated");
    let result = assert_saved_fixture_report(
        "crap_generated",
        &[
            ("default", root.clone(), root.join(".no-mistakes.yml")),
            ("exclude", root.clone(), root.join("exclude.yml")),
            ("baseline", root.clone(), root.join("baseline.yml")),
            ("include", root.clone(), root.join("include.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(
        result["baseline"]["report"]["rules"][0]["target"],
        "stale-baseline"
    );
    assert_eq!(result["default"], result["exclude"]);
    assert_eq!(result["exclude"]["exitCode"], 0);
    assert_eq!(result["include"]["exitCode"], 1);
    let findings = result["include"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["target"], "choose");
    assert!(findings[0]["message"]
        .as_str()
        .unwrap()
        .contains("CRAP score 6.00"));
}
