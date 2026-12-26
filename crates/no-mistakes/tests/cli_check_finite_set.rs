use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn finite_set_fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/rules/finite-set-consistency")
            .join(name),
    )
}

#[test]
fn finite_set_path_regex_min_size_fails_closed_for_empty_captures() {
    let root = finite_set_fixture("path-regex-empty-minsize");
    let out = Command::new(bin())
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join(".no-mistakes.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    let body = stdout(&out);
    let json: serde_json::Value = serde_json::from_str(&body).expect("stdout should be json");
    let rules = json["rules"].as_array().unwrap();

    assert!(!out.status.success(), "{body}");
    assert_eq!(
        rules
            .iter()
            .filter(|finding| finding["rule"] == "finite-set-consistency")
            .count(),
        2,
        "{body}"
    );
    assert!(rules.iter().any(|finding| {
        finding["rule"] == "finite-set-consistency"
            && finding["message"].as_str().is_some_and(|message| {
                message.contains("missingFiles") && message.contains("minSize is 1")
            })
    }));
    assert!(rules.iter().any(|finding| {
        finding["rule"] == "finite-set-consistency"
            && finding["message"].as_str().is_some_and(|message| {
                message.contains("missingLinks") && message.contains("minSize is 1")
            })
    }));
    assert!(rules.iter().all(|finding| {
        finding["rule"] != "finite-set-consistency"
            || !finding["message"]
                .as_str()
                .is_some_and(|message| message.contains("contains"))
    }));
}

#[test]
fn finite_set_yaml_string_selector_passes_and_reports_missing_values() {
    let pass_root = finite_set_fixture("yaml-string-selector/pass");
    let pass = Command::new(bin())
        .args(["check", "--root"])
        .arg(&pass_root)
        .arg("--config")
        .arg(pass_root.join(".no-mistakes.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(pass.status.success(), "{}", stdout(&pass));

    let fail_root = finite_set_fixture("yaml-string-selector/fail");
    let fail = Command::new(bin())
        .args(["check", "--root"])
        .arg(&fail_root)
        .arg("--config")
        .arg(fail_root.join(".no-mistakes.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    let body = stdout(&fail);
    let json: serde_json::Value = serde_json::from_str(&body).expect("stdout should be json");

    assert!(!fail.status.success(), "{body}");
    assert!(json["rules"].as_array().unwrap().iter().any(|finding| {
        finding["rule"] == "finite-set-consistency"
            && finding["target"] == "@acme/web"
            && finding["message"]
                .as_str()
                .is_some_and(|message| message.contains("permanentPackages contains"))
    }));
}

#[test]
fn finite_set_prefix_transform_filters_a_pnpm_workspace_yaml_and_a_json_package_json() {
    let pass_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../no-mistakes-rules-quality/fixtures/rules/finite-set-consistency/prefix-transform/pass",
    );
    let pass = Command::new(bin())
        .args(["check", "--root"])
        .arg(&pass_root)
        .arg("--config")
        .arg(pass_root.join(".no-mistakes.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert!(pass.status.success(), "{}", stdout(&pass));

    let fail_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../no-mistakes-rules-quality/fixtures/rules/finite-set-consistency/prefix-transform/fail",
    );
    let fail = Command::new(bin())
        .args(["check", "--root"])
        .arg(&fail_root)
        .arg("--config")
        .arg(fail_root.join(".no-mistakes.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    let body = stdout(&fail);
    let json: serde_json::Value = serde_json::from_str(&body).expect("stdout should be json");

    assert!(!fail.status.success(), "{body}");
    let rules = json["rules"].as_array().unwrap();
    assert!(rules.iter().any(|finding| {
        finding["rule"] == "finite-set-consistency"
            && finding["target"] == "api"
            && finding["message"]
                .as_str()
                .is_some_and(|message| message.contains("workspaceYamlBackendPackages contains"))
    }));
    assert!(rules.iter().any(|finding| {
        finding["rule"] == "finite-set-consistency"
            && finding["target"] == "cli"
            && finding["message"]
                .as_str()
                .is_some_and(|message| message.contains("packageJsonWorkspaces contains"))
    }));
}

#[test]
fn finite_set_reads_prepared_literal_declarations() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/finite-set-consistency/registry");
    for (config, expected) in [
        ("pass.yml", None),
        (
            "unsupported.yml",
            Some("unsupported computed or non-literal member"),
        ),
        ("missing.yml", Some("declaration not found")),
    ] {
        let out = Command::new(bin())
            .args(["check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(root.join(config))
            .args(["--format", "json"])
            .output()
            .unwrap();
        let body = stdout(&out);
        let json: serde_json::Value =
            serde_json::from_str(&body).unwrap_or_else(|error| panic!("{config}: {error}: {body}"));
        let findings = json["rules"].as_array().expect("rule findings");
        match expected {
            Some(message) => {
                assert!(!out.status.success(), "{config}: {body}");
                assert!(
                    findings.iter().any(|finding| finding["message"]
                        .as_str()
                        .is_some_and(|text| text.contains(message))),
                    "{config}: {body}",
                );
            }
            None => assert!(
                out.status.success() && findings.is_empty(),
                "{config}: {body}"
            ),
        }
    }
}

fn run_sources_check(config: &str) -> (std::process::ExitStatus, String, serde_json::Value) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/finite-set-consistency/sources");
    let out = Command::new(bin())
        .args(["check", "--root"])
        .arg(&root)
        .args(["--config", config, "--format", "json"])
        .output()
        .unwrap();
    let body = stdout(&out);
    let json =
        serde_json::from_str(&body).unwrap_or_else(|error| panic!("{config}: {error}: {body}"));
    (out.status, body, json)
}

#[test]
fn finite_set_registry_members_respect_overrides_and_reject_incomplete_sets() {
    use super::check_json_case::case;
    use super::check_json_snapshot::assert_saved_fixture;

    let dir = "test-cases/rules/finite-set-consistency/sources";
    assert_saved_fixture(
        "finite_set_registry_members",
        &[
            case("known", dir, "grove.yml"),
            case("unknown", dir, "grove-unknown.yml"),
        ],
    );
}

#[test]
fn finite_set_reads_long_json_keys_same_file_constants_and_named_unions() {
    let (status, body, json) = run_sources_check("pass.yml");
    assert!(status.success(), "{body}");
    assert!(json["rules"].as_array().unwrap().is_empty(), "{body}");
    assert!(json["advisories"].as_array().unwrap().is_empty(), "{body}");

    let (status, body, json) = run_sources_check("stale.yml");
    assert!(!status.success(), "{body}");
    let rules = json["rules"].as_array().unwrap();
    for left in [
        "jsonSelector",
        "jsonSequence",
        "arrayWithConst",
        "arrayWithChain",
        "arrayWithTpl",
        "arrayWithHelper",
        "arrayPropWithConst",
        "objPropWithConst",
        "unionStatus",
        "unionForward",
        "unionMultiHop",
        "unionDiamond",
        "stringUnionStatus",
    ] {
        let needle = format!("{left} contains `");
        assert!(
            rules.iter().any(|finding| finding["message"]
                .as_str()
                .is_some_and(|text| text.contains(&needle))),
            "missing comparison finding for {left}: {body}"
        );
    }
}

#[test]
fn finite_set_keeps_unreadable_constants_unions_and_json_fail_closed() {
    let expected_targets = [
        "IMPORTED_CONST",
        "LET_CONST",
        "DYNAMIC_CONST",
        "AMBIENT_CONST",
        "CYCLIC_CONST",
        "NON_STRING_CONST",
        "OBJECT_CONST_IN_ARRAY_PROP",
        "SCOPED_ARR",
        "WithImported",
        "WithOpen",
        "WithNullable",
        "WithCycle",
        "WithGeneric",
        "WithQualified",
    ];
    let (status, body, json) = run_sources_check("unreadable.yml");
    assert!(!status.success(), "{body}");
    let rules = json["rules"].as_array().unwrap();
    assert_eq!(rules.len(), expected_targets.len(), "{body}");
    for target in expected_targets {
        assert!(
            rules.iter().any(|finding| finding["target"] == target
                && finding["message"]
                    .as_str()
                    .is_some_and(|text| text.contains("is unanalyzable:"))),
            "missing unanalyzable finding for {target}: {body}"
        );
    }
    assert!(
        rules.iter().all(|finding| finding["message"]
            .as_str()
            .is_some_and(|text| !text.contains("contains") && !text.contains("minSize"))),
        "{body}"
    );

    let (status, body, json) = run_sources_check("unreadable-advise.yml");
    assert!(status.success(), "{body}");
    assert!(json["rules"].as_array().unwrap().is_empty(), "{body}");
    assert_eq!(
        json["advisories"].as_array().unwrap().len(),
        expected_targets.len(),
        "{body}"
    );

    let (status, body, json) = run_sources_check("unreadable-ignore.yml");
    assert!(status.success(), "{body}");
    assert!(json["rules"].as_array().unwrap().is_empty(), "{body}");
    assert!(json["advisories"].as_array().unwrap().is_empty(), "{body}");

    let (status, body, json) = run_sources_check("malformed-json.yml");
    assert!(!status.success(), "{body}");
    let incomplete = json["incomplete"].as_array().unwrap();
    assert!(
        incomplete.iter().any(|item| item["message"]
            .as_str()
            .is_some_and(|text| text.contains("could not parse") && text.contains("JSON"))),
        "{body}"
    );
}
