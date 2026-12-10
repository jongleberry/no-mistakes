use std::{path::Path, process::Command};

#[test]
fn test_no_duplicate_bodies_ratchets_configured_sibling_advisories() {
    let (_, fixture, _) = super::c(
        "sibling advisory",
        "test-no-duplicate-bodies/review/sibling/request",
        "advisory.yml",
    );
    let saved = super::super::saved_fixture::materialize_path(fixture.parent().unwrap());
    let root = saved.path().join("request");
    let config = root.join("advisory.yml");
    let kind = "advisory:test-no-duplicate-bodies";
    let written = check(&root, &config, &["--write-baseline"], 0);
    assert_eq!(written["baselineRatchet"]["counts"][kind]["baselined"], 1);
    let baseline = std::fs::read_to_string(root.join("baseline.json")).unwrap();
    assert!(!baseline.contains(root.parent().unwrap().to_str().unwrap()));
    assert!(baseline.contains("@project/"), "{baseline}");

    let checked = check(&root, &config, &[], 0);
    assert_eq!(checked["baselineRatchet"]["counts"][kind]["baselined"], 1);
    assert_eq!(checked["baselineRatchet"]["counts"][kind]["stale"], 0);

    let shifted = saved.path().join("external/tests/second.test.js");
    std::fs::copy(saved.path().join("shifted-second.js"), shifted).unwrap();
    let checked = check(&root, &config, &[], 0);
    assert_eq!(checked["baselineRatchet"]["counts"][kind]["baselined"], 1);
    let message = checked["advisories"][0]["message"].as_str().unwrap();
    assert!(message.contains("second.test.js:2"), "{checked}");

    let overlapping = root.join("advisory-overlap.yml");
    let unchanged = check(&root, &overlapping, &["--write-baseline"], 0);
    assert_eq!(unchanged["baselineRatchet"]["counts"][kind]["baselined"], 1);
    assert_eq!(
        std::fs::read_to_string(root.join("baseline.json")).unwrap(),
        baseline
    );

    let local = root.join("advisory-local.yml");
    check(&root, &local, &["--write-baseline"], 0);
    assert_eq!(
        std::fs::read_to_string(root.join("baseline.json")).unwrap(),
        baseline
    );

    let narrowed = root.join("advisory-first.yml");
    let stale = check(&root, &narrowed, &[], 1);
    assert_eq!(stale["baselineRatchet"]["counts"][kind]["stale"], 1);
    let output = super::duplicate_bodies_cli(&root, &narrowed, "github");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let annotation = String::from_utf8(output.stdout).unwrap();
    assert_eq!(annotation.lines().count(), 1, "{annotation}");
    assert!(
        annotation
            .starts_with("::error title=advisory%3Atest-no-duplicate-bodies::Stale baseline entry"),
        "{annotation}"
    );
    check(&root, &narrowed, &["--write-baseline"], 0);
    let baseline: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("baseline.json")).unwrap())
            .unwrap();
    assert_eq!(baseline["entries"], serde_json::json!([]));

    std::fs::copy(
        saved.path().join("suppressed-first.js"),
        saved.path().join("external/tests/first.test.js"),
    )
    .unwrap();
    let exempted = check(&root, &config, &["--include-suppressed"], 0);
    assert_eq!(exempted["baselineRatchet"]["counts"][kind]["exempted"], 1);
    let site = &exempted["baselineRatchet"]["exempted"][0];
    assert!(
        site["file"].as_str().unwrap().starts_with("@project/"),
        "{exempted}"
    );
    assert_eq!(site["exemption"], "mirrored external contract");
}

#[test]
fn test_no_duplicate_bodies_keeps_file_suppressions_for_fatal_parses_and_hashbangs() {
    let (_, root, config) = super::c(
        "file suppressions",
        "test-no-duplicate-bodies/review/fatal",
        ".no-mistakes.yml",
    );
    let report = check(&root, &config, &["--include-suppressed"], 0);
    assert!(report["incomplete"].is_null(), "{report}");
    assert_eq!(report["rules"], serde_json::json!([]));
    let suppressed = report["suppressed"].as_array().unwrap();
    assert_eq!(suppressed.len(), 2, "{report}");
    for entry in suppressed {
        assert_eq!(entry["file"], "with-hashbang.test.js");
        assert_eq!(
            entry["directive"],
            serde_json::json!({"kind": "file", "line": 2})
        );
    }
}

pub(super) fn check(
    root: &Path,
    config: &Path,
    extra: &[&str],
    expected_code: i32,
) -> serde_json::Value {
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--format", "json", "--root"])
        .arg(root)
        .arg("--config")
        .arg(config)
        .args(extra)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(expected_code), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}
