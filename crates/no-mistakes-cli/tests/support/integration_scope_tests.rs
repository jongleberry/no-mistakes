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

use std::collections::{BTreeMap, BTreeSet};

struct ParsedRoute {
    name: String,
    cargo_test_packages: BTreeSet<String>,
    include: globset::GlobSet,
    exclude: globset::GlobSet,
}

struct WorkspaceMember {
    member: String,
    package: String,
    sources: Vec<String>,
    depends_on_core: bool,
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

fn single_glob(pattern: &str) -> globset::GlobSet {
    let mut builder = globset::GlobSetBuilder::new();
    let normalized = no_mistakes_rule_kernel::paths::normalize_glob(pattern);
    builder.add(globset::Glob::new(&normalized).unwrap());
    builder.build().unwrap()
}

fn parse_cargo_test_packages(argv: &[&str]) -> BTreeSet<String> {
    let mut packages = BTreeSet::new();
    if !argv.starts_with(&["cargo", "test"]) {
        return packages;
    }
    let mut index = 2;
    while index < argv.len() {
        let token = argv[index];
        if (token == "-p" || token == "--package") && index + 1 < argv.len() {
            packages.insert(argv[index + 1].to_string());
            index += 2;
            continue;
        }
        if let Some(package) = token.strip_prefix("--package=") {
            packages.insert(package.to_string());
        }
        index += 1;
    }
    packages
}

fn matches_route(route: &ParsedRoute, path: &str) -> bool {
    route.include.is_match(path) && !route.exclude.is_match(path)
}

fn collect_rs_files(repo_root: &Path, member: &str, subdir: &str, out: &mut Vec<String>) {
    let start = repo_root.join(member).join(subdir);
    if !start.is_dir() {
        return;
    }
    let mut stack = vec![start];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let file_type = path.symlink_metadata().unwrap().file_type();
            if file_type.is_dir() {
                let name = path.file_name().and_then(std::ffi::OsStr::to_str);
                if matches!(name, Some("fixtures" | "test-cases")) {
                    continue;
                }
                stack.push(path);
            } else if path.extension().and_then(std::ffi::OsStr::to_str) == Some("rs") {
                let rel = path.strip_prefix(repo_root).unwrap();
                out.push(rel.to_str().unwrap().replace('\\', "/"));
            }
        }
    }
}

fn crate_source_files(repo_root: &Path, member: &str) -> Vec<String> {
    let has_entry = ["src/lib.rs", "src/main.rs"]
        .iter()
        .any(|rel| repo_root.join(member).join(rel).is_file());
    assert!(
        has_entry,
        "workspace member {member} has neither src/lib.rs nor src/main.rs"
    );
    // Exclude `fixtures/`, `test-cases/`, and Criterion `benches/` (not built by
    // `cargo test --lib --bins --tests`).
    let mut sources = Vec::new();
    collect_rs_files(repo_root, member, "src", &mut sources);
    collect_rs_files(repo_root, member, "tests", &mut sources);
    let build_rs = format!("{member}/build.rs");
    if repo_root.join(&build_rs).is_file() {
        sources.push(build_rs);
    }
    sources.sort();
    sources.dedup();
    sources
}

fn parse_routes(config: &serde_yaml::Value) -> Vec<ParsedRoute> {
    config["checks"]["commands"]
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
            ParsedRoute {
                name,
                cargo_test_packages: parse_cargo_test_packages(&argv),
                include: compile_route_globs(entry, "include"),
                exclude: compile_route_globs(entry, "exclude"),
            }
        })
        .collect()
}

fn load_workspace_members(repo_root: &Path) -> Vec<WorkspaceMember> {
    let workspace: toml::Value =
        toml::from_str(&std::fs::read_to_string(repo_root.join("Cargo.toml")).unwrap()).unwrap();
    workspace["workspace"]["members"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| {
            let member = value.as_str().unwrap().to_string();
            let manifest: toml::Value = toml::from_str(
                &std::fs::read_to_string(repo_root.join(&member).join("Cargo.toml")).unwrap(),
            )
            .unwrap();
            let package = manifest["package"]["name"].as_str().unwrap().to_string();
            let depends_on_core = manifest
                .get("dependencies")
                .and_then(toml::Value::as_table)
                .is_some_and(|deps| deps.contains_key("no-mistakes-core"));
            let sources = crate_source_files(repo_root, &member);
            WorkspaceMember {
                member,
                package,
                sources,
                depends_on_core,
            }
        })
        .collect()
}

fn load_cli_dependencies(repo_root: &Path) -> BTreeSet<String> {
    let cli_manifest: toml::Value = toml::from_str(
        &std::fs::read_to_string(repo_root.join("crates/no-mistakes-cli/Cargo.toml")).unwrap(),
    )
    .unwrap();
    cli_manifest["dependencies"]
        .as_table()
        .unwrap()
        .keys()
        .cloned()
        .collect()
}

fn validate_workspace_crate_routes(
    members: &[WorkspaceMember],
    routes: &[ParsedRoute],
    cli_deps: &BTreeSet<String>,
) -> Vec<String> {
    let mut errors = Vec::new();
    let member_by_name: BTreeMap<&str, &WorkspaceMember> = members
        .iter()
        .map(|member| (member.package.as_str(), member))
        .collect();
    for member in members {
        for source in &member.sources {
            let covered = routes.iter().any(|route| {
                route.cargo_test_packages.contains(&member.package) && matches_route(route, source)
            });
            if !covered {
                errors.push(format!(
                    "workspace crate {} ({source}) matches no `cargo test -p {}` route in .no-mistakes.yml",
                    member.member, member.package
                ));
            }
        }
    }
    let integration_route = routes
        .iter()
        .find(|route| route.name == "rust-integration-validation")
        .unwrap();
    let napi_route = routes
        .iter()
        .find(|route| route.name == "rust-napi-validation")
        .unwrap();
    let mut tier2b_checked = Vec::new();
    for dep in cli_deps {
        let Some(member) = member_by_name.get(dep.as_str()) else {
            continue;
        };
        if !member.depends_on_core {
            continue;
        }
        for source in &member.sources {
            if !matches_route(integration_route, source) {
                errors.push(format!(
                    "Tier 2b crate {dep} ({source}) must match rust-integration-validation"
                ));
            }
            if !matches_route(napi_route, source) {
                errors.push(format!(
                    "Tier 2b crate {dep} ({source}) must match rust-napi-validation"
                ));
            }
        }
        tier2b_checked.push(dep.as_str());
    }
    assert!(
        tier2b_checked.len() >= 7,
        "expected at least 7 Tier 2b crates above no-mistakes-core, got {tier2b_checked:?}"
    );
    errors
}

fn load_repo_route_inputs() -> (Vec<WorkspaceMember>, Vec<ParsedRoute>, BTreeSet<String>) {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let config: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(repo_root.join(".no-mistakes.yml")).unwrap())
            .unwrap();
    (
        load_workspace_members(&repo_root),
        parse_routes(&config),
        load_cli_dependencies(&repo_root),
    )
}

#[test]
fn every_workspace_crate_source_matches_a_rust_validation_route() {
    let (members, routes, cli_deps) = load_repo_route_inputs();
    let errors = validate_workspace_crate_routes(&members, &routes, &cli_deps);
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn crate_listed_only_in_integration_and_napi_routes_fails_guard() {
    let (members, routes, cli_deps) = load_repo_route_inputs();
    let filtered: Vec<_> = routes
        .into_iter()
        .filter(|route| route.name != "rust-register-ops-validation")
        .collect();
    let errors = validate_workspace_crate_routes(&members, &filtered, &cli_deps);
    assert!(
        errors.iter().any(|error| {
            error.contains("crates/no-mistakes-register-ops/src/lib.rs")
                && error.contains("-p no-mistakes-register-ops")
        }),
        "expected lib.rs to require -p no-mistakes-register-ops, got:\n{}",
        errors.join("\n")
    );
    assert!(
        errors.iter().any(|error| {
            error.contains("crates/no-mistakes-register-ops/src/dynamodb.rs")
                && error.contains("-p no-mistakes-register-ops")
        }),
        "expected dynamodb.rs to require -p no-mistakes-register-ops, got:\n{}",
        errors.join("\n")
    );
}

#[test]
fn entry_only_route_fails_guard_on_other_crate_sources() {
    let (members, mut routes, cli_deps) = load_repo_route_inputs();
    let route = routes
        .iter_mut()
        .find(|route| route.name == "rust-register-ops-validation")
        .unwrap();
    route.include = single_glob("crates/no-mistakes-register-ops/src/lib.rs");
    route.exclude = globset::GlobSet::empty();
    let errors = validate_workspace_crate_routes(&members, &routes, &cli_deps);
    assert!(
        !errors
            .iter()
            .any(|error| error.contains("crates/no-mistakes-register-ops/src/lib.rs")),
        "entry source should still match narrowed route, got:\n{}",
        errors.join("\n")
    );
    assert!(
        errors.iter().any(|error| {
            error.contains("crates/no-mistakes-register-ops/src/dynamodb.rs")
                && error.contains("-p no-mistakes-register-ops")
        }),
        "non-entry source should fail narrowed route, got:\n{}",
        errors.join("\n")
    );
}
