use super::{c, duplicate_bodies_cli};

#[test]
fn test_no_duplicate_bodies_keeps_paths_with_shared_directory_prefixes() {
    super::assert_saved_fixture(
        "test_no_duplicate_bodies_path_order",
        &[c(
            "shared directory prefix",
            "test-no-duplicate-bodies/path-order",
            ".no-mistakes.yml",
        )],
    );
}

#[test]
fn test_no_duplicate_bodies_selects_each_application_once() {
    let (_, root, config) = c(
        "separate applications",
        "test-no-duplicate-bodies/selection",
        ".no-mistakes.yml",
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--format", "human", "--verbose-timings", "--root"])
        .arg(root)
        .arg("--config")
        .arg(config)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    // Finding, rules-skill pointer, and count summary follow the heading.
    assert_eq!(stdout.lines().count(), 4, "{stdout}");
    assert!(stdout.starts_with("blocking findings (1):\n"), "{stdout}");
    assert!(
        stdout.contains("Rules skill for these findings: testing-rules"),
        "{stdout}"
    );
    assert!(stdout.contains("second catalog case"), "{stdout}");
    assert!(!stdout.contains("independent catalog case"), "{stdout}");
    assert!(
        stderr
            .lines()
            .any(|line| line == "[work] test_no_duplicate_bodies.selections: 2"),
        "{stderr}"
    );
}

#[test]
fn test_no_duplicate_bodies_audit_advisory_breaks_an_empty_baseline() {
    let (_, root, config) = c(
        "audit advisory",
        "test-no-duplicate-bodies/review/audit",
        "advise.yml",
    );
    let output = duplicate_bodies_cli(&root, &config, "json");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["advisories"][0]["line"], 2);
    assert_eq!(
        report["advisories"][0]["target"],
        "test-no-duplicate-bodies"
    );
    assert_eq!(
        report["baselineRatchet"]["counts"]["advisory:invalid-disable-directive"]["new"],
        1
    );
}

#[test]
fn test_no_duplicate_bodies_audit_escapes_text_records() {
    let (_, root, config) = c(
        "audit output",
        "test-no-duplicate-bodies/review/output",
        "audit.yml",
    );
    for format in ["human", "paths", "md"] {
        let output = duplicate_bodies_cli(&root, &config, format);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(
            !stdout.contains("##[") && !stdout.contains('\u{2028}'),
            "{stdout}"
        );
        let locations = stdout
            .lines()
            .filter(|line| line.contains(r"audit\u{2028}\u{23}#[example].test.js"))
            .count();
        assert_eq!(locations, 1, "{stdout}");
    }
}

#[test]
fn suppression_audit_escapes_workflow_markers_for_any_directive_target() {
    let (_, root, config) = c(
        "audit unknown target",
        "test-no-duplicate-bodies/review/audit-unknown-target",
        ".no-mistakes.yml",
    );
    for format in ["human", "md"] {
        let output = duplicate_bodies_cli(&root, &config, format);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(!stdout.contains("unknown##[notice]"), "{stdout}");
        assert!(!stdout.contains("::error::injected"), "{stdout}");
        let escaped_target = if format == "md" {
            "unknown\\\\u{23}\\#\\[notice\\]"
        } else {
            "unknown\\u{23}#[notice]"
        };
        assert!(stdout.contains(escaped_target), "{stdout}");
    }

    let output = duplicate_bodies_cli(&root, &config, "json");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let finding = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|finding| finding["file"] == "unknown-target.test.js")
        .unwrap();
    assert_eq!(finding["target"], "unknown##[notice]");
    assert!(finding["message"]
        .as_str()
        .unwrap()
        .contains("unknown##[notice]"));
}

#[test]
fn test_no_duplicate_bodies_structured_output_preserves_decoded_delimiters() {
    let (_, root, config) = c(
        "structured output",
        "test-no-duplicate-bodies/review/output",
        ".no-mistakes.yml",
    );
    let json = duplicate_bodies_cli(&root, &config, "json");
    let yaml = duplicate_bodies_cli(&root, &config, "yml");
    for output in [&json, &yaml] {
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(!stdout.contains("##["), "{stdout}");
        assert!(
            stdout.starts_with('{') && stdout.contains(":: delimiters"),
            "{stdout}"
        );
    }
    let json: serde_json::Value = serde_json::from_slice(&json.stdout).unwrap();
    let yaml: serde_json::Value = serde_yaml::from_slice(&yaml.stdout).unwrap();
    assert_eq!(json, yaml);
    assert!(json["rules"][0]["file"].as_str().unwrap().contains("##["));
    let message = json["rules"][0]["message"].as_str().unwrap();
    assert!(message.contains("##["));
    assert!(
        message.starts_with("Controls round trip \u{7f}\u{85}\u{9f}: "),
        "{message}"
    );
}

#[test]
fn test_no_duplicate_bodies_sibling_uses_one_locationless_github_annotation() {
    let (_, root, config) = c(
        "sibling annotations",
        "test-no-duplicate-bodies/review/sibling/request",
        "advisory-empty.yml",
    );
    let output = duplicate_bodies_cli(&root, &config, "github");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(stdout.lines().count(), 1, "{stdout}");
    assert!(
        stdout.starts_with("::error title=advisory%3Atest-no-duplicate-bodies::"),
        "{stdout}"
    );
    assert!(stdout.contains("first external case"), "{stdout}");

    let config = root.join(".no-mistakes.yml");
    let output = duplicate_bodies_cli(&root, &config, "github");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(stdout.lines().count(), 1, "{stdout}");
    assert!(
        stdout.starts_with("::error title=test-no-duplicate-bodies::"),
        "{stdout}"
    );
}
