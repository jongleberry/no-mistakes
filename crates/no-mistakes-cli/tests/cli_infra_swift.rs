use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

fn run_in(root: &Path, args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .arg("--root")
        .arg(root.to_str().unwrap())
        .output()
        .expect("no-mistakes should run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be utf8")
}

// --- infra ---

#[test]
fn infra_resource_refs_json_lists_referencing_blocks() {
    let root = fixture("terraform-basic");
    let output = run_in(
        &root,
        &["infra", "resource-refs", "aws_route53_record.foo", "--json"],
    );
    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let addresses: Vec<&str> = json
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["address"].as_str().unwrap())
        .collect();
    assert!(addresses.contains(&"aws_lb.web"));
    assert!(addresses.contains(&"output.record_id"));
}

#[test]
fn infra_resource_refs_renders_all_formats() {
    let root = fixture("terraform-basic");
    for format in ["yml", "md", "paths", "human"] {
        let output = run_in(
            &root,
            &[
                "infra",
                "resource-refs",
                "aws_route53_record.foo",
                "--format",
                format,
            ],
        );
        assert!(output.status.success(), "format {format} failed");
        assert!(stdout(&output).contains("main.tf"), "format {format}");
    }
}

#[test]
fn infra_outputs_reports_exports_and_consumers() {
    let root = fixture("terraform-basic");
    for format in ["json", "yml", "md", "paths", "human"] {
        let output = run_in(
            &root,
            &[
                "infra",
                "outputs",
                "infra/modules/network",
                "--format",
                format,
            ],
        );
        assert!(output.status.success(), "format {format} failed");
    }
    let output = run_in(
        &root,
        &["infra", "outputs", "infra/modules/network", "--json"],
    );
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(json["exports"][0]["name"], "zone_id");
    assert_eq!(json["consumers"][0]["output"], "zone_id");
}

#[test]
fn infra_test_for_finds_covering_test() {
    let root = fixture("terraform-basic");
    for format in ["json", "yml", "md", "paths", "human"] {
        let output = run_in(
            &root,
            &[
                "infra",
                "test-for",
                "infra/envs/prod/main.tf",
                "--format",
                format,
            ],
        );
        assert!(output.status.success(), "format {format} failed");
    }
    let output = run_in(
        &root,
        &[
            "infra",
            "test-for",
            "infra/envs/prod/main.tf",
            "--format",
            "paths",
        ],
    );
    assert!(stdout(&output).contains("network.test.mts"));
}

// --- swift ---

#[test]
fn swift_importers_lists_importing_files() {
    let root = fixture("swift-test-plan");
    let file = "swift-clients/core/Sources/ExampleAPI/Endpoint.swift";
    for format in ["yml", "md", "paths", "human"] {
        let output = run_in(&root, &["swift", "importers", file, "--format", format]);
        assert!(output.status.success(), "format {format} failed");
    }
    let output = run_in(&root, &["swift", "importers", file, "--json"]);
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let files: Vec<&str> = json["importers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["file"].as_str().unwrap())
        .collect();
    assert!(files.iter().any(|f| f.ends_with("APIClient.swift")));
    assert_eq!(json["warnings"].as_array().unwrap().len(), 0);
}

#[test]
fn swift_test_targets_reports_covering_target() {
    let root = fixture("swift-test-plan");
    let file = "swift-clients/core/Sources/ExampleAPI/Endpoint.swift";
    for format in ["yml", "md", "paths", "human"] {
        let output = run_in(&root, &["swift", "test-targets", file, "--format", format]);
        assert!(output.status.success(), "format {format} failed");
    }
    let output = run_in(&root, &["swift", "test-targets", file, "--json"]);
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(json["testTargets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["target"].as_str().unwrap())
        .any(|target| target == "ExampleCoreTests"));
    assert_eq!(json["warnings"].as_array().unwrap().len(), 0);
}

#[test]
fn swift_test_targets_uses_declared_base_commands() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/swift-native-topology/fixture"),
    );
    let config = root.join("runner-argv.no-mistakes.yml");
    let output = run_in(
        &root,
        &[
            "swift",
            "test-targets",
            "swift-clients/core/Sources/ExampleCore/APIClient.swift",
            "--config",
            config.to_str().unwrap(),
            "--json",
        ],
    );
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let command = |target: &str| {
        json["testTargets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["target"] == target)
            .unwrap_or_else(|| panic!("{target} missing"))["command"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(
        command("ExampleAndroidTests"),
        "'host'\\''s swift' test --package-path 'swift-clients/android' --filter '^ExampleAndroidTests\\.'"
    );
    assert_eq!(
        command("ExampleCoreTests"),
        "swift test --package-path 'swift-clients/core' --filter '^ExampleCoreTests\\.'"
    );
    assert_eq!(
        command("ExampleUITests"),
        "'/opt/Swift 6.3/usr/bin/swift' test --package-path 'swift-clients/ui' --filter '^ExampleUITests\\.'"
    );
}

#[test]
fn swift_importers_and_test_targets_surface_xcode_warnings() {
    let root = fixture("swift-xcode-broken");
    let file = "ios/SampleTests.swift";
    for subcommand in ["importers", "test-targets"] {
        let output = run_in(&root, &["swift", subcommand, file, "--json"]);
        assert!(output.status.success(), "subcommand {subcommand} failed");
        let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        let warnings = json["warnings"].as_array().expect("warnings array");
        assert!(
            warnings.iter().any(|w| {
                w["type"] == "swift-xcode-incomplete"
                    && w["file"]
                        .as_str()
                        .is_some_and(|f| f.contains("Broken.xcodeproj/project.pbxproj"))
            }),
            "expected pbxproj warning in {subcommand}: {json}"
        );
        for format in ["yml", "md", "human"] {
            let formatted = run_in(&root, &["swift", subcommand, file, "--format", format]);
            assert!(formatted.status.success(), "{subcommand} {format} failed");
            assert!(
                stdout(&formatted).contains("swift-xcode-incomplete"),
                "{subcommand} {format} missing warning: {}",
                stdout(&formatted)
            );
        }
        let paths = run_in(&root, &["swift", subcommand, file, "--format", "paths"]);
        assert!(paths.status.success());
        assert!(
            String::from_utf8_lossy(&paths.stderr).contains("swift-xcode-incomplete"),
            "{subcommand} paths missing stderr warning"
        );
    }
}

#[test]
fn swift_queries_show_the_line_of_an_unread_target() {
    let root = fixture("swift-manifest-target-helpers").with_file_name("unread");
    let file = "Sources/Core/Core.swift";
    let query = |format| run_in(&root, &["swift", "test-targets", file, "--format", format]);
    let json: serde_json::Value = serde_json::from_str(&stdout(&query("json"))).unwrap();
    let first = &json["warnings"][0];
    assert_eq!(first["type"], "swift-manifest-incomplete");
    assert_eq!(first["file"], "Package.swift");
    assert_eq!(first["line"], 50);
    let expected = "Package.swift:50";
    assert!(stdout(&query("human")).contains(expected));
    assert!(stdout(&query("md")).contains(expected));
    let paths = query("paths");
    assert!(String::from_utf8_lossy(&paths.stderr).contains(expected));

    let plan = |format| {
        let plan = ["tests", "plan", "swift", "--changed-file", file];
        stdout(&run_in(&root, &[&plan[..], &["--format", format]].concat()))
    };
    let warnings = serde_json::from_str::<serde_json::Value>(&plan("json")).unwrap();
    assert_eq!(warnings["warnings"], json["warnings"]);
    assert!(plan("md").contains("(`Package.swift:50`)"));
}

#[test]
fn graph_queries_warn_on_stderr_about_unread_swift_projects() {
    let manifests = fixture("swift-manifest-target-helpers").with_file_name("unread");
    let xcode = fixture("swift-xcode-broken");
    let cases = [
        (
            &manifests,
            "Sources/Core/Core.swift",
            "warning: Package.swift:50: Incomplete Swift package manifest analysis.",
        ),
        (
            &xcode,
            "ios/SampleTests.swift",
            "Broken.xcodeproj/project.pbxproj: Incomplete Xcode project analysis.",
        ),
    ];
    for (root, file, expected) in cases {
        for command in ["dependents", "dependencies"] {
            for format in ["json", "paths"] {
                let output = run_in(root, &[command, file, "--format", format]);
                assert!(output.status.success(), "{command} {format} failed");
                let stderr = String::from_utf8_lossy(&output.stderr);
                assert!(stderr.contains(expected), "{command} {format}: {stderr}");
            }
        }
    }
}

#[test]
fn native_queries_reject_mistyped_inputs_but_keep_valid_empty_answers() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/cli-json-empty/fixture");
    for (group, command, typo, valid) in [
        (
            "swift",
            "importers",
            "Sources/Quiet/Typo.swift",
            "Sources/Quiet/Quiet.swift",
        ),
        (
            "swift",
            "test-targets",
            "Sources/Quiet/Typo.swift",
            "Sources/Quiet/Quiet.swift",
        ),
        ("infra", "outputs", "infrra", "infra"),
        ("infra", "test-for", "infra/typo.tf", "infra/main.tf"),
        (
            "infra",
            "resource-refs",
            "null_resource.typo",
            "null_resource.quiet",
        ),
    ] {
        let missing = run_in(&root, &[group, command, typo, "--json"]);
        assert_eq!(missing.status.code(), Some(2), "{missing:?}");
        assert!(
            String::from_utf8_lossy(&missing.stderr).contains(typo),
            "{missing:?}"
        );
        let clean = run_in(&root, &[group, command, valid, "--json"]);
        assert!(clean.status.success(), "{clean:?}");
        let value: serde_json::Value = serde_json::from_slice(&clean.stdout).unwrap();
        let results = match command {
            "importers" => &value["importers"],
            "test-targets" => &value["testTargets"],
            "outputs" => &value["exports"],
            _ => &value,
        };
        assert_eq!(results, &serde_json::json!([]), "{command}: {value}");
    }
}

#[test]
fn skipped_sources_do_not_supply_queue_jobs() {
    let root = fixture("queue-skipped-processors");
    let output = run_in(
        &root,
        &[
            "dependencies",
            "producer.ts",
            "--relationship",
            "queue",
            "--format",
            "json",
        ],
    );
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let files = report["files"].to_string();
    assert!(
        files.contains("sendCode") && files.contains("sms/processors.ts"),
        "{report}"
    );
    assert!(
        !files.contains("sendWelcome") && !files.contains("email/processors.ts"),
        "{report}"
    );
    assert!(
        report["diagnostics"]
            .to_string()
            .contains("email/processors.ts"),
        "{report}"
    );
}

#[test]
fn skipped_sources_are_reported_by_infra() {
    let root = fixture("infra-skipped-outputs");
    let query = |args: &[&str]| {
        let result = run_in(&root, args);
        assert!(
            result.status.success() && result.stderr.is_empty(),
            "{result:?}"
        );
        serde_json::from_slice::<serde_json::Value>(&result.stdout).unwrap()
    };
    let listed = query(&["infra", "outputs", "infra", "--json"]);
    assert_eq!(
        listed["skipped_files"],
        serde_json::json!(["infra/hidden.tf"])
    );
    assert_eq!(listed["exports"].as_array().unwrap().len(), 1);
    assert_eq!(listed["exports"][0]["name"], "visible");
    let control = query(&[
        "infra",
        "outputs",
        "infra",
        "--config",
        "control.yml",
        "--json",
    ]);
    assert!(control.get("skipped_files").is_none());
    assert_eq!(control["exports"].as_array().unwrap().len(), 2);
    for (command, value) in [
        ("test-for", "infra/hidden.tf"),
        ("resource-refs", "aws_sqs_queue.mail"),
    ] {
        let rows = query(&["infra", command, value, "--json"]);
        let report = query(&["infra", command, value, "--include-skipped", "--json"]);
        assert!(rows.is_array());
        assert_eq!(report["rows"], rows);
        assert_eq!(report["skipped_files"], listed["skipped_files"]);
    }
}

#[test]
fn skipped_sources_explain_unknown_terraform_addresses() {
    let root = fixture("infra-skipped-outputs");
    for flag in [None, Some("--include-skipped")] {
        let mut args = vec!["infra", "resource-refs", "aws_sqs_queue.hidden", "--json"];
        args.extend(flag);
        let output = run_in(&root, &args);
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains("unknown Terraform resource address: aws_sqs_queue.hidden"),
            "{error}"
        );
        assert!(
            error.contains("skipped Terraform files: infra/hidden.tf"),
            "{error}"
        );
        args.extend(["--config", "control.yml"]);
        let control = run_in(&root, &args);
        assert!(
            control.status.success() && control.stderr.is_empty(),
            "{control:?}"
        );
    }
}
