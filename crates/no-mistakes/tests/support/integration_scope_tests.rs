use super::{plan, repository_routes, routes, Path};

#[test]
fn core_suite_modules_and_root_cargo_inputs_select_their_own_scopes() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/impacted-checks/rust-integration-validation");
    let modules = [
        "crates/no-mistakes/Cargo.toml",
        "crates/no-mistakes/tests/cli_test_plan_dotnet.rs",
        "crates/no-mistakes/tests/postgres_catalog_real/bounded.rs",
    ];
    let shared = [".no-mistakes.yml", "Cargo.lock", "Cargo.toml"];
    for (name, files, package_flags) in [
        (
            "rust-integration-validation",
            &modules[..],
            &["-p", "no-mistakes"][..],
        ),
        (
            "rust-workspace-validation",
            &shared[..],
            &["--workspace"][..],
        ),
        (
            "rust-workspace-validation",
            &[".cargo/workspace-validation.toml"][..],
            &["--workspace"][..],
        ),
        (
            "rust-workspace-validation",
            &["Cargo.lock", modules[1]][..],
            &["--workspace"][..],
        ),
        (
            "rust-workspace-validation",
            &[
                "Cargo.lock",
                "crates/no-mistakes/tests/common/saved_fixture.rs",
            ][..],
            &["--workspace"][..],
        ),
    ] {
        let mut paths = files.to_vec();
        paths.push("crates/no-mistakes/src/tests/plan/framework.rs");
        let report = routes(&fixture, &paths);
        let mut command = vec!["cargo", "test", "--locked"];
        command.extend_from_slice(package_flags);
        command.extend(["--all-features", "--lib", "--bins", "--tests"]);
        if package_flags == ["--workspace"] {
            command.extend(["--config", ".cargo/workspace-validation.toml"]);
        }
        assert_eq!(report["fallback_triggered"], false);
        assert_eq!(
            report["checks"],
            serde_json::json!([{"name": name, "kind": "generic", "command": command, "files": files}])
        );
    }
}

#[test]
fn fixture_config_mirrors_the_integration_validation_routes() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let configured = |root: &Path| -> Vec<serde_yaml::Value> {
        let text = std::fs::read_to_string(root.join(".no-mistakes.yml")).unwrap();
        let config: serde_yaml::Value = serde_yaml::from_str(&text).unwrap();
        config["checks"]["commands"]
            .as_sequence()
            .unwrap()
            .iter()
            .filter(|check| {
                matches!(
                    check["name"].as_str(),
                    Some(
                        "rust-integration-validation"
                            | "rust-invocation-cli-validation"
                            | "rust-invocation-macos-smoke"
                            | "rust-workspace-validation"
                    )
                )
            })
            .cloned()
            .collect()
    };
    let fixture = repo_root.join("test-cases/impacted-checks/rust-integration-validation");
    let expected = configured(&repo_root);
    assert_eq!(expected.len(), 4);
    assert_eq!(configured(&fixture), expected);
}

#[test]
fn shared_fixture_helper_selects_both_packages_and_macos_smoke() {
    let report = repository_routes(&["crates/no-mistakes/tests/common/saved_fixture.rs"]);
    assert_eq!(report["fallback_triggered"], false);
    let checks: Vec<_> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|check| (check["name"].as_str().unwrap(), check["command"].clone()))
        .collect();
    assert_eq!(
        checks,
        [
            (
                "rust-integration-validation",
                serde_json::json!([
                    "cargo",
                    "test",
                    "--locked",
                    "-p",
                    "no-mistakes",
                    "--all-features",
                    "--lib",
                    "--bins",
                    "--tests"
                ])
            ),
            (
                "rust-invocation-validation",
                serde_json::json!([
                    "cargo",
                    "test",
                    "--locked",
                    "-p",
                    "no-mistakes-invocation",
                    "--lib",
                    "--test",
                    "windows_job_object"
                ])
            ),
            (
                "rust-invocation-macos-smoke",
                serde_json::json!([
                    "node",
                    ".github/scripts/smoke.cjs",
                    "macos",
                    "local-cli-rust"
                ])
            ),
        ]
    );
}

#[test]
fn core_manifest_selects_the_napi_consumer_without_workspace_fallback() {
    let report = repository_routes(&["crates/no-mistakes/Cargo.toml"]);
    assert_eq!(report["fallback_triggered"], false);
    let checks = report["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 3, "{checks:?}");
    let napi = checks
        .iter()
        .find(|check| check["name"] == "rust-napi-validation")
        .unwrap();
    assert_eq!(
        napi["command"],
        serde_json::json!([
            "cargo",
            "test",
            "--locked",
            "-p",
            "no-mistakes-napi",
            "--lib",
            "--features",
            "test-instrumentation"
        ])
    );
}

#[test]
fn a_selected_superseding_check_keeps_its_name_when_commands_are_identical() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/impacted-checks/superseding-command-name");
    for (files, expected) in [
        (&["lock", "suite"][..], "workspace"),
        (&["another-suite", "lock", "suite"][..], "workspace"),
        (&["another-suite", "lock"][..], "second-workspace"),
        (&["lock"][..], "earlier"),
    ] {
        let report = routes(&fixture, files);
        assert_eq!(
            report["checks"],
            serde_json::json!([{
                "name": expected, "kind": "generic", "command": ["workspace-tests"], "files": files
            }])
        );
    }
}

#[test]
fn superseding_command_merges_framework_files_without_reclassifying_the_test() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/impacted-checks/superseding-command-name");
    let report = plan(&fixture, &["lint-config", "lint-setup", "src/foo.ts"], &[]);
    assert_eq!(
        report["checks"],
        serde_json::json!([{
            "name": "combined-vitest",
            "kind": "test",
            "command": ["vitest", "--project", "unit", "src/foo.test.ts"],
            "files": ["lint-config", "lint-setup", "src/foo.test.ts"]
        }])
    );
}

#[test]
fn resolver_only_edits_select_the_shared_cli_harness() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/impacted-checks/rust-integration-validation");
    let path = "crates/no-mistakes-invocation/tests/cli_invocation/workspace_cli.rs";
    let report = routes(&fixture, &[path]);
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(
        report["checks"],
        serde_json::json!([{
            "name": "rust-invocation-cli-validation",
            "kind": "generic",
            "command": [
                "cargo", "test", "--locked", "-p", "no-mistakes", "--test", "suite_cli_queries",
                "--config", ".cargo/workspace-validation.toml", "cli_invocation::"
            ],
            "files": [path],
        }])
    );
    let report = routes(&fixture, &["Cargo.lock", path]);
    let checks = report["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 1);
    assert_eq!(checks[0]["name"], "rust-workspace-validation");
    assert_eq!(checks[0]["files"], serde_json::json!(["Cargo.lock", path]));
}
