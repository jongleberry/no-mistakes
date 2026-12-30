use super::{plan, routes, Path};

#[test]
fn core_suite_modules_and_root_cargo_inputs_select_their_own_scopes() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/impacted-checks/rust-integration-validation");
    let modules = [
        "crates/no-mistakes-cli/Cargo.toml",
        "crates/no-mistakes-cli/tests/cli_test_plan_dotnet.rs",
        "crates/no-mistakes-cli/tests/postgres_catalog_real/bounded.rs",
        "crates/no-mistakes/Cargo.toml",
    ];
    let shared = [".no-mistakes.yml", "Cargo.lock", "Cargo.toml"];
    for (name, files, package_flags) in [
        (
            "rust-integration-validation",
            &modules[..],
            &["-p", "no-mistakes-core", "-p", "no-mistakes"][..],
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
                "crates/no-mistakes-cli/tests/common/saved_fixture.rs",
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

fn compile_route_globs(entry: &serde_yaml::Value, key: &str) -> globset::GlobSet {
    let mut builder = globset::GlobSetBuilder::new();
    if let Some(items) = entry.get(key).and_then(serde_yaml::Value::as_sequence) {
        for pat in items.iter().filter_map(serde_yaml::Value::as_str) {
            let normalized = no_mistakes_rule_kernel::paths::normalize_glob(pat);
            builder.add(globset::Glob::new(&normalized).unwrap());
        }
    }
    builder.build().unwrap()
}

fn matches_route(route: &(String, bool, globset::GlobSet, globset::GlobSet), path: &str) -> bool {
    route.2.is_match(path) && !route.3.is_match(path)
}

fn entry_source(repo_root: &Path, member: &str) -> String {
    for rel in ["src/lib.rs", "src/main.rs"] {
        let candidate = format!("{member}/{rel}");
        if repo_root.join(&candidate).is_file() {
            return candidate;
        }
    }
    panic!("workspace member {member} has neither src/lib.rs nor src/main.rs");
}

#[test]
fn every_workspace_crate_source_matches_a_rust_validation_route() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let workspace: toml::Value =
        toml::from_str(&std::fs::read_to_string(repo_root.join("Cargo.toml")).unwrap()).unwrap();
    let config: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(repo_root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    let routes: Vec<_> = config["checks"]["commands"]
        .as_sequence()
        .unwrap()
        .iter()
        .map(|entry| {
            let name = entry["name"].as_str().unwrap().to_string();
            let argv: Vec<_> = entry["command"]
                .as_sequence()
                .unwrap()
                .iter()
                .filter_map(serde_yaml::Value::as_str)
                .collect();
            let is_rust_validation =
                name.ends_with("-validation") && argv.starts_with(&["cargo", "test"]);
            (
                name,
                is_rust_validation,
                compile_route_globs(entry, "include"),
                compile_route_globs(entry, "exclude"),
            )
        })
        .collect();
    let members: Vec<&str> = workspace["workspace"]["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap())
        .collect();
    let mut member_by_name = std::collections::BTreeMap::new();
    for member in &members {
        let source = entry_source(&repo_root, member);
        assert!(
            routes
                .iter()
                .any(|route| route.1 && matches_route(route, &source)),
            "workspace crate {member} ({source}) matches no cargo test *-validation route in .no-mistakes.yml"
        );
        let manifest: toml::Value = toml::from_str(
            &std::fs::read_to_string(repo_root.join(member).join("Cargo.toml")).unwrap(),
        )
        .unwrap();
        let pkg_name = manifest["package"]["name"].as_str().unwrap().to_string();
        let depends_on_core = manifest
            .get("dependencies")
            .and_then(toml::Value::as_table)
            .is_some_and(|deps| deps.contains_key("no-mistakes-core"));
        member_by_name.insert(pkg_name, (source, depends_on_core));
    }
    let cli_manifest: toml::Value = toml::from_str(
        &std::fs::read_to_string(repo_root.join("crates/no-mistakes-cli/Cargo.toml")).unwrap(),
    )
    .unwrap();
    let integration_route = routes
        .iter()
        .find(|route| route.0 == "rust-integration-validation")
        .unwrap();
    let napi_route = routes
        .iter()
        .find(|route| route.0 == "rust-napi-validation")
        .unwrap();
    let mut tier2b_checked = Vec::new();
    for dep in cli_manifest["dependencies"].as_table().unwrap().keys() {
        let Some((source, true)) = member_by_name.get(dep) else {
            continue;
        };
        assert!(
            matches_route(integration_route, source),
            "Tier 2b crate {dep} ({source}) must match rust-integration-validation"
        );
        assert!(
            matches_route(napi_route, source),
            "Tier 2b crate {dep} ({source}) must match rust-napi-validation"
        );
        tier2b_checked.push(dep.as_str());
    }
    assert!(
        tier2b_checked.len() >= 7,
        "expected at least 7 Tier 2b crates above no-mistakes-core, got {tier2b_checked:?}"
    );
}
