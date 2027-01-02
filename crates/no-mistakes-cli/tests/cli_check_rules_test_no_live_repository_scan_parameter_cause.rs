use std::path::PathBuf;

const RULE: &str = "test-no-live-repository-scan";
const CASES: [&str; 18] = [
    "live-path",
    "omitted-argument",
    "unproven-variable",
    "forwarded-parameter",
    "namespace-import",
    "default-import",
    "dynamic-import",
    "require-import",
    "vi-mock",
    "non-direct-reference",
    "not-named-function",
    "reassigned-parameter",
    "multibyte-argument",
    "multiline-property",
    "anonymous-callback",
    "forwarded-anonymous",
    "temp-climbs",
    "climbing-argument",
];

fn root(name: &str) -> PathBuf {
    crate::check_json_snapshot::rules_path(RULE, "parameter-cause", name)
}

#[test]
fn parameter_cause_check_json_snapshot() {
    let cases: Vec<_> = CASES
        .into_iter()
        .map(|name| {
            let root = root(name);
            (name, root.clone(), root.join(".no-mistakes.yml"))
        })
        .collect();
    crate::check_json_snapshot::assert_saved_fixture(
        "test_no_live_repository_scan_parameter_cause",
        &cases,
    );
}

#[test]
fn multiline_arguments_name_the_selected_value_and_its_line() {
    let root = root("multiline-property");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .args(["--format", "json"])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let advisories = report["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 3, "{report}");
    for (finding, expected) in advisories.iter().zip([
        "root.mts:20 passes `root`, an unproven variable, as property `root`",
        "root.mts:24 passes `directory`, an unproven variable, as property `directory`",
        "root.mts:27 passes `directory`, an unproven variable",
    ]) {
        assert!(
            finding["message"].as_str().unwrap().contains(expected),
            "{finding}"
        );
    }
}

#[test]
fn temporary_directory_parent_stays_unproven() {
    let root = root("temp-climbs");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--format", "json", "--root"])
        .arg(&root)
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let advisories = report["advisories"].as_array().unwrap();
    assert!(report["rules"].as_array().unwrap().is_empty(), "{report}");
    assert_eq!(advisories.len(), 1, "{report}");
    assert_eq!(advisories[0]["file"], "root.mts");
    assert_eq!(advisories[0]["line"], 4);
    assert_eq!(advisories[0]["target"], "unresolved root");
}

#[test]
fn proof_cases_scan_callers() {
    let fixture = root("spies");
    let cases = [
        "root",
        "shadow",
        "optional",
        "mutation",
        "alias",
        "conditional",
        "scanner",
    ]
    .map(|name| {
        (
            name,
            fixture.clone(),
            fixture.join(if name == "root" {
                ".no-mistakes.yml".to_owned()
            } else {
                format!("{name}.yml")
            }),
        )
    });
    crate::check_json_snapshot::assert_saved_fixture("scan_callers", &cases);
}

#[test]
fn advisory_proof_scan_inputs() {
    let cases = ["directory-url", "direct-require", "imported-temp"].map(|name| {
        let fixture = root(name);
        (name, fixture.clone(), fixture.join(".no-mistakes.yml"))
    });
    crate::check_json_snapshot::assert_saved_fixture("scan_input_proofs", &cases);
}

#[test]
fn chained_scan_uses_the_scanner_arguments_or_the_source_excerpt() {
    let fixture = root("chained-scan");
    let exact = root("chained-scan-exact");
    let multibyte = root("chained-scan-multibyte");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "chained_scan_arguments",
        &[
            ("chain", fixture.clone(), fixture.join(".no-mistakes.yml")),
            ("exact_limit", exact.clone(), exact.join(".no-mistakes.yml")),
            (
                "multibyte_limit",
                multibyte.clone(),
                multibyte.join(".no-mistakes.yml"),
            ),
        ],
        &[],
        &[],
    );
    let advisories = reports["chain"]["report"]["advisories"].as_array().unwrap();
    for (line, expected) in [
        (1, r#"enumerates `"src"`"#),
        (2, r#"enumerates `"*.txt"` with options `{ cwd: base }`"#),
        (
            3,
            "a directory at `factory().readdirSync(first).readdirSync(second);`",
        ),
        (4, r#"a directory at `require("node:fs").readdirSync();`"#),
    ] {
        assert!(
            advisories
                .iter()
                .any(|item| item["line"] == line
                    && item["message"].as_str().unwrap().contains(expected)),
            "{reports}"
        );
    }

    let exact_line = std::fs::read_to_string(exact.join("root.ts")).unwrap();
    let exact_line = exact_line.trim_end();
    assert_eq!(exact_line.len(), 160);
    let exact_report = &reports["exact_limit"]["report"];
    assert_eq!(exact_report["rules"], serde_json::json!([]));
    let exact_advisories = exact_report["advisories"].as_array().unwrap();
    assert_eq!(exact_advisories.len(), 1, "{exact_report}");
    let exact_msg = exact_advisories[0]["message"].as_str().unwrap();
    assert!(
        exact_msg.contains(&format!("a directory at `{exact_line}`")),
        "{exact_msg}"
    );
    assert!(!exact_msg.contains('…'), "{exact_msg}");

    let multi_line = std::fs::read_to_string(multibyte.join("root.ts")).unwrap();
    let multi_line = multi_line.trim_end();
    assert!(multi_line.len() > 160);
    assert_eq!(multi_line.floor_char_boundary(160), 159);
    let multi_prefix = &multi_line[..159];
    let multi_report = &reports["multibyte_limit"]["report"];
    assert_eq!(multi_report["rules"], serde_json::json!([]));
    let multi_advisories = multi_report["advisories"].as_array().unwrap();
    assert_eq!(multi_advisories.len(), 1, "{multi_report}");
    let multi_msg = multi_advisories[0]["message"].as_str().unwrap();
    assert!(
        multi_msg.contains(&format!("a directory at `{multi_prefix}…`")),
        "{multi_msg}"
    );
    assert!(!multi_msg.contains('—'), "{multi_msg}");
}
