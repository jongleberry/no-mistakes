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
fn test_no_duplicate_bodies_ratchets_an_unknown_swift_base_in_a_sibling_project() {
    let (_, fixture, _) = super::c(
        "sibling unknown base",
        "test-no-duplicate-bodies/review/sibling/request",
        "native.yml",
    );
    let saved = super::super::saved_fixture::materialize_path(fixture.parent().unwrap());
    let root = saved.path().join("request");
    let config = root.join("native.yml");
    let kind = "advisory:test-no-duplicate-bodies";
    let written = check(&root, &config, &["--write-baseline"], 0);
    assert_eq!(written["baselineRatchet"]["counts"][kind]["baselined"], 1);
    let baseline = std::fs::read_to_string(root.join("baseline.json")).unwrap();
    assert!(baseline.contains("@project/"), "{baseline}");
    assert!(!baseline.contains(root.parent().unwrap().to_str().unwrap()));
    let checked = check(&root, &config, &[], 0);
    assert_eq!(
        checked["baselineRatchet"]["counts"][kind],
        serde_json::json!({"baselined": 1, "exempted": 0, "new": 0, "stale": 0}),
        "{checked}"
    );

    std::fs::copy(
        saved.path().join("suppressed-vendor.swift"),
        saved.path().join("external/native/VendorTests.swift"),
    )
    .unwrap();
    check(&root, &config, &["--write-baseline"], 0);
    let exempted = check(&root, &config, &["--include-suppressed"], 0);
    let site = &exempted["baselineRatchet"]["exempted"][0];
    assert!(
        site["file"].as_str().unwrap().starts_with("@project/"),
        "{exempted}"
    );
    assert_eq!(site["exemption"], "base is in another package");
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

#[test]
fn test_no_duplicate_bodies_keeps_distinct_groups_when_same_line_titles_collide() {
    let reports = super::assert_saved_fixture_report(
        "test_no_duplicate_bodies_same_line_groups",
        &[super::c(
            "same-line groups",
            "test-no-duplicate-bodies/review/same-line-groups",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    let rules = reports["same-line groups"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(rules.len(), 2, "{reports}");

    let (_, fixture, _) = super::c(
        "same-line advisory",
        "test-no-duplicate-bodies/review/same-line-groups",
        "advisory.yml",
    );
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let config = root.join("advisory.yml");
    let kind = "advisory:test-no-duplicate-bodies";
    let written = check(root, &config, &["--write-baseline"], 0);
    assert_eq!(written["baselineRatchet"]["counts"][kind]["baselined"], 2);
    let baseline: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("baseline.json")).unwrap())
            .unwrap();
    let entries = baseline["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 2, "{baseline}");
    assert_ne!(entries[0]["fingerprint"], entries[1]["fingerprint"]);

    let checked = check(root, &config, &[], 0);
    assert_eq!(
        checked["baselineRatchet"]["counts"][kind],
        serde_json::json!({"baselined": 2, "exempted": 0, "new": 0, "stale": 0}),
        "{checked}"
    );

    let (_, prefix_fixture, _) = super::c(
        "same-line prefix",
        "test-no-duplicate-bodies/review/same-line-prefix",
        ".no-mistakes.yml",
    );
    let prefix = check(
        &prefix_fixture,
        &prefix_fixture.join(".no-mistakes.yml"),
        &[],
        1,
    );
    let prefix_rules = prefix["rules"].as_array().unwrap();
    assert_eq!(prefix_rules.len(), 2, "{prefix}");
    assert_ne!(prefix_rules[0]["message"], prefix_rules[1]["message"]);
    assert!(
        prefix_rules.iter().all(|entry| entry["message"]
            .as_str()
            .unwrap()
            .contains("suite.test.js:1:")),
        "{prefix}"
    );
}

#[test]
fn test_no_duplicate_bodies_accepts_top_level_return_in_implicit_commonjs_packages() {
    let reports = super::assert_saved_fixture_report(
        "test_no_duplicate_bodies_implicit_commonjs",
        &[super::c(
            "implicit commonjs",
            "test-no-duplicate-bodies/review/implicit-commonjs",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
    let report = &reports["implicit commonjs"]["report"];
    assert_eq!(report["rules"].as_array().unwrap().len(), 1, "{report}");
    let incomplete = report["incomplete"].as_array().unwrap();
    assert_eq!(incomplete.len(), 1, "{report}");
    assert_eq!(incomplete[0]["file"], "esm/wrapper.test.js");

    let (_, bare_fixture, _) = super::c(
        "bare commonjs",
        "test-no-duplicate-bodies/review/implicit-commonjs-bare",
        ".no-mistakes.yml",
    );
    let saved = super::super::saved_fixture::materialize_path(&bare_fixture);
    let root = saved.path();
    let bare = check(root, &root.join(".no-mistakes.yml"), &[], 1);
    assert!(bare["incomplete"].is_null(), "{bare}");
    assert_eq!(bare["rules"].as_array().unwrap().len(), 1, "{bare}");

    let (_, siblings_fixture, _) = super::c(
        "implicit commonjs siblings",
        "test-no-duplicate-bodies/review/implicit-commonjs-siblings",
        ".no-mistakes.yml",
    );
    let siblings = check(
        &siblings_fixture,
        &siblings_fixture.join(".no-mistakes.yml"),
        &[],
        1,
    );
    assert_eq!(siblings["rules"].as_array().unwrap().len(), 1, "{siblings}");
    let mut incomplete_files: Vec<_> = siblings["incomplete"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["file"].as_str().unwrap())
        .collect();
    incomplete_files.sort_unstable();
    assert_eq!(
        incomplete_files,
        vec!["invalid-type/wrapper.test.js", "malformed/wrapper.test.js"],
        "{siblings}"
    );
}

#[test]
fn test_no_duplicate_bodies_prunes_literal_at_project_version1_baselines() {
    let (_, fixture, _) = super::c(
        "literal @project",
        "test-no-duplicate-bodies/review/literal-at-project",
        ".no-mistakes.yml",
    );
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let config = root.join(".no-mistakes.yml");
    let stale = check(root, &config, &[], 1);
    assert_eq!(
        stale["baselineRatchet"]["counts"]["advisory:unused-disable-directive"]["stale"], 2,
        "{stale}"
    );
    assert_eq!(
        stale["baselineRatchet"]["counts"]["advisory:invalid-disable-directive"]["stale"], 1,
        "{stale}"
    );
    assert_eq!(
        stale["baselineRatchet"]["counts"]["advisory:test-no-duplicate-bodies"]["stale"], 1,
        "{stale}"
    );

    let github = super::duplicate_bodies_cli(root, &config, "github");
    assert_eq!(github.status.code(), Some(1), "{github:?}");
    let annotation = String::from_utf8(github.stdout).unwrap();
    for expected in [
        "::error file=@project/tests/example.js,title=advisory%3Aunused-disable-directive::Stale baseline entry",
        "::error file=@project/tests/example.js,title=advisory%3Ainvalid-disable-directive::Stale baseline entry",
        "::error file=@project/tests/example.js,title=advisory%3Atest-no-duplicate-bodies::Stale baseline entry",
        "::error file=@project/root.js,title=advisory%3Aunused-disable-directive::Stale baseline entry",
    ] {
        assert!(annotation.contains(expected), "{annotation}");
    }

    check(root, &config, &["--write-baseline"], 0);
    let baseline: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("baseline.json")).unwrap())
            .unwrap();
    assert_eq!(baseline["entries"], serde_json::json!([]));
}

#[test]
fn test_no_duplicate_bodies_keeps_file_and_line_for_sibling_suppression_baseline_errors() {
    let (_, fixture, _) = super::c(
        "sibling suppression github",
        "test-no-duplicate-bodies/review/sibling/request",
        "review-audit.yml",
    );
    let (_, empty_fixture, _) = super::c(
        "empty baseline",
        "test-no-duplicate-bodies/review/same-line-groups",
        "advisory.yml",
    );
    let saved = super::super::saved_fixture::materialize_path(fixture.parent().unwrap());
    let root = saved.path().join("request");
    std::fs::copy(
        empty_fixture.join("empty-baseline.json"),
        root.join("baseline.json"),
    )
    .unwrap();
    let config = root.join("review-audit.yml");
    let github = super::duplicate_bodies_cli(&root, &config, "github");
    assert_eq!(github.status.code(), Some(1), "{github:?}");
    let annotation = String::from_utf8(github.stdout).unwrap();
    assert!(
        annotation.contains("/external/tests/review-audit.js,line=1,title=advisory%3Aunused-disable-directive::New advisory:unused-disable-directive:"),
        "{annotation}"
    );

    let invalid_config = root.join("invalid-audit.yml");
    let invalid_github = super::duplicate_bodies_cli(&root, &invalid_config, "github");
    assert_eq!(invalid_github.status.code(), Some(1), "{invalid_github:?}");
    let invalid_annotation = String::from_utf8(invalid_github.stdout).unwrap();
    assert!(
        invalid_annotation.contains("/external/tests/invalid-audit.js,line=1,title=advisory%3Ainvalid-disable-directive::New advisory:invalid-disable-directive:"),
        "{invalid_annotation}"
    );
    assert!(
        invalid_annotation.contains("::error title=advisory%3Atest-no-duplicate-bodies::New advisory:test-no-duplicate-bodies:"),
        "{invalid_annotation}"
    );
}

#[test]
fn test_no_duplicate_bodies_disambiguates_groups_across_overlapping_applications() {
    let (_, fixture, _) = super::c(
        "overlapping scopes",
        "test-no-duplicate-bodies/review/overlapping-scopes",
        "exact.yml",
    );
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let kind = "advisory:test-no-duplicate-bodies";

    // Exact duplicate groups across overlapping scopes: alpha appears once (not twice)
    // and consumes a single baseline count.
    let exact_config = root.join("exact.yml");
    let written = check(root, &exact_config, &["--write-baseline"], 0);
    let advisories = written["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 3, "{written}");
    let alpha_copies = advisories
        .iter()
        .filter(|entry| {
            let msg = entry["message"].as_str().unwrap();
            msg.contains("a.test.js:1:27") || !msg.contains("c.test.js") && !msg.contains(":95")
        })
        .count();
    assert_eq!(alpha_copies, 1, "{written}");
    assert_eq!(written["baselineRatchet"]["counts"][kind]["baselined"], 3);
    let baseline: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("baseline.json")).unwrap())
            .unwrap();
    let entries = baseline["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 3, "{baseline}");
    assert!(
        entries.iter().all(|entry| entry["count"] == 1),
        "{baseline}"
    );
    let checked = check(root, &exact_config, &[], 0);
    assert_eq!(
        checked["baselineRatchet"]["counts"][kind],
        serde_json::json!({"baselined": 3, "exempted": 0, "new": 0, "stale": 0}),
        "{checked}"
    );

    // Strict-prefix groups across overlapping scopes: single group stays unqualified
    // (no spurious :column from duplicate applications) and colliding same-line groups
    // emit once each with :column.
    let prefix = check(root, &root.join("prefix.yml"), &[], 1);
    let prefix_rules = prefix["rules"].as_array().unwrap();
    assert_eq!(prefix_rules.len(), 3, "{prefix}");
    let single = prefix_rules
        .iter()
        .find(|entry| entry["file"] == "prefix-single.test.js")
        .unwrap();
    assert!(
        single["message"]
            .as_str()
            .unwrap()
            .contains("\"short\" at prefix-single.test.js:2, \"long\" at prefix-single.test.js:5."),
        "{prefix}"
    );
    let colliding: Vec<_> = prefix_rules
        .iter()
        .filter(|entry| entry["file"] == "prefix-colliding.test.js")
        .collect();
    assert_eq!(colliding.len(), 2, "{prefix}");
    assert!(
        colliding.iter().all(|entry| entry["message"]
            .as_str()
            .unwrap()
            .contains("prefix-colliding.test.js:1:")),
        "{prefix}"
    );

    // Suppression-generated findings across overlapping scopes: suppressed alpha
    // appears once with :column and consumes one exemption (not both qualified and unqualified).
    std::fs::copy(root.join("empty-baseline.json"), root.join("baseline.json")).unwrap();
    let suppressed = check(
        root,
        &root.join("suppressed.yml"),
        &["--include-suppressed"],
        1,
    );
    let exempted = suppressed["baselineRatchet"]["exempted"]
        .as_array()
        .unwrap();
    let alpha_exempted = exempted
        .iter()
        .filter(|entry| {
            let msg = entry["message"].as_str().unwrap();
            !msg.contains("0-early.test.js") && !msg.contains("suppressed-a.test.js:2:105")
        })
        .count();
    assert_eq!(alpha_exempted, 1, "{suppressed}");
    assert_eq!(exempted.len(), 3, "{suppressed}");
}
