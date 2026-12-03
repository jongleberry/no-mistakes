//! Keep explicit Cargo test registration complete as integration modules are added.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[path = "integration_registration.rs"]
mod integration_registration;
#[path = "integration_registration_tests.rs"]
mod integration_registration_tests;

#[test]
fn every_integration_source_is_registered_once() {
    let crate_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tests = crate_root.join("tests");
    let manifest: toml::Value =
        toml::from_str(&std::fs::read_to_string(crate_root.join("Cargo.toml")).unwrap()).unwrap();
    assert_eq!(manifest["package"]["autotests"].as_bool(), Some(false));
    let mut sources = Vec::new();
    for target in manifest["test"].as_array().unwrap() {
        // Feature-gating a suite would silently drop formerly unconditional tests.
        assert!(target.get("required-features").is_none());
        let source = crate_root.join(target["path"].as_str().unwrap());
        assert_eq!(source.parent(), Some(tests.as_path()));
        sources.push((
            source,
            target["name"].as_str().unwrap().starts_with("suite_"),
        ));
    }
    let registrations = integration_registration::collect(&tests, &sources).unwrap();
    let expected: BTreeMap<_, _> = std::fs::read_dir(&tests)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter_map(|path| {
            if path.extension().is_some_and(|extension| extension == "rs") {
                Some(path)
            } else if path.is_dir() && path.join("main.rs").is_file() {
                // Cargo also auto-discovered tests/<name>/main.rs before consolidation.
                Some(path.join("main.rs"))
            } else {
                None
            }
        })
        .map(|path| {
            (
                path.strip_prefix(&tests)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/"),
                1,
            )
        })
        .collect();
    // New root sources must join a suite; duplicates and missing files fail too.
    assert_eq!(registrations, expected);
}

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
            modules,
            &["-p", "no-mistakes"][..],
        ),
        ("rust-workspace-validation", shared, &["--workspace"][..]),
    ] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .arg("impacted-checks")
            .args(files)
            .arg("crates/no-mistakes/src/tests/plan/framework.rs")
            .arg("--root")
            .arg(&fixture)
            .args(["--generic-only", "--format", "json"])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let mut command = vec!["cargo", "test", "--locked"];
        command.extend_from_slice(package_flags);
        command.extend(["--all-features", "--lib", "--bins", "--tests"]);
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
                    Some("rust-integration-validation" | "rust-workspace-validation")
                )
            })
            .cloned()
            .collect()
    };
    let fixture = repo_root.join("test-cases/impacted-checks/rust-integration-validation");
    let expected = configured(&repo_root);
    assert_eq!(expected.len(), 2);
    assert_eq!(configured(&fixture), expected);
}

fn repository_routes(paths: &[&str]) -> serde_json::Value {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .arg("impacted-checks")
        .args(paths)
        .arg("--root")
        .arg(repo_root)
        .args(["--generic-only", "--format", "json"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn shared_fixture_helper_selects_both_consumer_packages() {
    let report = repository_routes(&["crates/no-mistakes/tests/common/saved_fixture.rs"]);
    assert_eq!(report["fallback_triggered"], false);
    let checks: Vec<_> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|check| check["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        checks,
        ["rust-integration-validation", "rust-invocation-validation"]
    );
}

#[test]
fn engine_changes_select_only_focused_rust_commands() {
    let report = repository_routes(&[
        "crates/no-mistakes-postgres-engine/src/lib.rs",
        "crates/no-mistakes/tests/postgres_engine_contract.rs",
    ]);
    assert_eq!(report["fallback_triggered"], false);
    let rust_checks = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|check| check["command"][0] == "cargo")
        .map(|check| check["command"].clone())
        .collect::<Vec<_>>();
    assert_eq!(
        rust_checks,
        [
            serde_json::json!([
                "cargo",
                "test",
                "--locked",
                "-p",
                "no-mistakes",
                "--test",
                "suite_contracts",
                "postgres_engine_contract::"
            ]),
            serde_json::json!([
                "cargo",
                "test",
                "--locked",
                "-p",
                "no-mistakes-postgres-engine",
                "--features",
                "test-instrumentation"
            ])
        ]
    );
}

#[test]
fn executed_sql_projection_changes_run_the_engine_contract() {
    let paths = [
        "crates/no-mistakes/src/codebase/postgres/executed_source.rs",
        "crates/no-mistakes/src/codebase/postgres/executed_source/output.rs",
    ];
    let report = repository_routes(&paths);
    let contract = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["name"] == "rust-postgres-engine-contract")
        .expect("projection changes must select the consumer contract");
    assert_eq!(contract["files"], serde_json::json!(paths));
}

#[test]
fn rule_kernel_changes_select_only_focused_rust_commands() {
    let crate_suite =
        serde_json::json!(["cargo", "test", "--locked", "-p", "no-mistakes-rule-kernel"]);
    let contract = serde_json::json!([
        "cargo",
        "test",
        "--locked",
        "-p",
        "no-mistakes",
        "--test",
        "suite_contracts",
        "rule_kernel_contract::"
    ]);
    for file in [
        "crates/no-mistakes-rule-kernel/src/finding.rs",
        "crates/no-mistakes-rule-kernel/Cargo.toml",
        "crates/no-mistakes-rule-kernel/tests/baseline.rs",
    ] {
        let report = repository_routes(&[file]);
        assert_eq!(report["fallback_triggered"], false, "{file}");
        let rust_checks = report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|check| check["command"][0] == "cargo")
            .map(|check| check["command"].clone())
            .collect::<Vec<_>>();
        assert_eq!(
            rust_checks,
            vec![contract.clone(), crate_suite.clone()],
            "{file}"
        );
    }

    let contract_only = repository_routes(&["crates/no-mistakes/tests/rule_kernel_contract.rs"]);
    assert_eq!(contract_only["fallback_triggered"], false);
    let contract_checks = contract_only["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|check| check["command"][0] == "cargo")
        .map(|check| check["command"].clone())
        .collect::<Vec<_>>();
    assert_eq!(contract_checks, vec![contract.clone()]);

    let baseline_fixture = repository_routes(&["fixtures/metrics/complexity/baseline-valid.json"]);
    assert_eq!(baseline_fixture["fallback_triggered"], false);
    let fixture_checks = baseline_fixture["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|check| check["command"][0] == "cargo")
        .map(|check| check["command"].clone())
        .collect::<Vec<_>>();
    assert!(fixture_checks.contains(&crate_suite), "{fixture_checks:?}");
    assert!(fixture_checks.contains(&contract), "{fixture_checks:?}");
}

#[test]
fn napi_changes_select_only_focused_rust_commands() {
    let crate_suite = serde_json::json!([
        "cargo",
        "test",
        "--locked",
        "-p",
        "no-mistakes-napi",
        "--lib",
        "--features",
        "test-instrumentation"
    ]);
    let contract = serde_json::json!([
        "node",
        "--test",
        "crates/no-mistakes/tests/napi-contract.cjs"
    ]);
    for file in [
        "crates/no-mistakes-napi/src/lib.rs",
        "crates/no-mistakes-napi/Cargo.toml",
    ] {
        let report = repository_routes(&[file]);
        assert_eq!(report["warnings"], serde_json::json!([]), "{file}");
        assert_eq!(report["fallback_triggered"], false, "{file}");
        let selected = report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|check| check["command"][0] == "cargo" || check["command"][0] == "node")
            .map(|check| check["command"].clone())
            .collect::<Vec<_>>();
        assert_eq!(
            selected,
            vec![crate_suite.clone(), contract.clone()],
            "{file}"
        );
    }

    for contract_file in [
        "crates/no-mistakes/tests/napi-contract.cjs",
        "packages/no-mistakes/index.js",
        "fixtures/napi/real-addon-dependencies/entry.ts",
    ] {
        let report = repository_routes(&[contract_file]);
        assert_eq!(report["fallback_triggered"], false, "{contract_file}");
        let selected = report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|check| check["command"][0] == "cargo" || check["command"][0] == "node")
            .map(|check| check["command"].clone())
            .collect::<Vec<_>>();
        assert_eq!(selected, vec![contract.clone()], "{contract_file}");
    }

    for fixture_file in [
        "fixtures/napi/derived-resolve-batching/fixture.ts",
        "fixtures/napi/derived-resolve-fact-parity/invalid-utf8.ts",
        "fixtures/napi/collect-diagnostics/reports.json",
        "fixtures/napi-api/invalid-project-config/.no-mistakes.yml",
        "fixtures/napi/analyze-project-symbol-graph-only/entry.ts",
        "test-cases/codebase-analysis/analyze-serialize-once/requests.json",
    ] {
        let fixture_report = repository_routes(&[fixture_file]);
        assert_eq!(
            fixture_report["fallback_triggered"], false,
            "{fixture_file}"
        );
        let fixture_checks = fixture_report["checks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|check| check["command"][0] == "cargo" || check["command"][0] == "node")
            .map(|check| check["command"].clone())
            .collect::<Vec<_>>();
        assert_eq!(fixture_checks, vec![crate_suite.clone()], "{fixture_file}");
    }
}

#[test]
fn napi_dedicated_fixtures_are_covered_by_validation_scope() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let napi_src = repo_root.join("crates/no-mistakes-napi/src");
    let mut stack = vec![napi_src];
    let mut referenced = BTreeSet::new();
    let mut all_source = String::new();
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
                all_source.push_str(&std::fs::read_to_string(&path).unwrap());
                all_source.push('\n');
            }
        }
    }
    for base in ["fixtures/napi", "fixtures/napi-api"] {
        for entry in std::fs::read_dir(repo_root.join(base)).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_dir() && all_source.contains(&name) {
                referenced.insert(format!("{base}/{name}/probe.ts"));
            }
        }
    }
    assert!(
        referenced.len() >= 12,
        "expected all N-API fixture directories referenced in crates/no-mistakes-napi/src, found {referenced:?}"
    );
    let probes: Vec<&str> = referenced.iter().map(String::as_str).collect();
    let report = repository_routes(&probes);
    let validation_files: BTreeSet<String> = report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|check| check["name"] == "rust-napi-validation")
        .expect("rust-napi-validation must be selected")["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap().to_owned())
        .collect();
    let missing: Vec<&String> = referenced
        .iter()
        .filter(|path| !validation_files.contains(*path))
        .collect();
    assert!(
        missing.is_empty(),
        "N-API fixture directories missing from rust-napi-validation: {missing:?}"
    );
}

fn cargo_checks(report: &serde_json::Value) -> Vec<serde_json::Value> {
    report["checks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|check| check["command"][0] == "cargo")
        .map(|check| check["command"].clone())
        .collect()
}

#[test]
fn ts_analysis_changes_select_only_focused_rust_commands() {
    let crate_suite =
        serde_json::json!(["cargo", "test", "--locked", "-p", "no-mistakes-ts-analysis"]);
    let contract = serde_json::json!([
        "cargo",
        "test",
        "--locked",
        "-p",
        "no-mistakes",
        "--test",
        "suite_contracts",
        "ts_analysis_contract::"
    ]);
    for file in [
        "crates/no-mistakes-ts-analysis/src/ts_resolver.rs",
        "crates/no-mistakes-ts-analysis/Cargo.toml",
        "fixtures/tsconfig/workspace-resolution/apps/web/src/entry.ts",
    ] {
        let report = repository_routes(&[file]);
        assert_eq!(report["fallback_triggered"], false, "{file}");
        assert_eq!(
            cargo_checks(&report),
            vec![contract.clone(), crate_suite.clone()],
            "{file}"
        );
    }

    for file in [
        "crates/no-mistakes/tests/ts_analysis_contract.rs",
        "fixtures/gitignore/non-git-discovery/src/visible.mts",
    ] {
        let report = repository_routes(&[file]);
        assert_eq!(report["fallback_triggered"], false, "{file}");
        assert_eq!(cargo_checks(&report), vec![contract.clone()], "{file}");
    }
    for file in [
        "crates/no-mistakes/fixtures/fetch-http-helpers/client.ts",
        "crates/no-mistakes/fixtures/ts-resolver/trailing-slash-directory/main.ts",
        "crates/no-mistakes/fixtures/workspaces/bad-workspaces-field/package.json",
        "fixtures/test-plan/resource-impact/consumer.ts",
        "fixtures/tsconfig/dotted-config-paths/tsconfig.json",
        "test-cases/ast-snippets/ts-http-calls/fixture/walk-all.tsx",
        "test-cases/ast-snippets/ts-queues/fixture/factory-const-bindings.ts",
        "test-cases/ast-snippets/ts-routes/fixture/route-helper-basic.ts",
        "test-cases/codebase-analysis/ts-resolver/fixture/dotted-stem/src/main.mts",
        "test-cases/lang-frontends/http-client-boundaries/fixture/optional-route-segments.tsv",
    ] {
        let report = repository_routes(&[file]);
        assert_eq!(report["fallback_triggered"], false, "{file}");
        assert_eq!(cargo_checks(&report), vec![crate_suite.clone()], "{file}");
    }
}

#[test]
fn ts_facts_changes_select_only_focused_rust_commands() {
    let crate_suite = serde_json::json!([
        "cargo",
        "test",
        "--locked",
        "-p",
        "no-mistakes-ts-facts",
        "--features",
        "test-instrumentation"
    ]);
    let contract = serde_json::json!([
        "cargo",
        "test",
        "--locked",
        "-p",
        "no-mistakes",
        "--test",
        "suite_contracts",
        "ts_facts_contract::"
    ]);
    for file in [
        "crates/no-mistakes-ts-facts/src/ast.rs",
        "crates/no-mistakes-ts-facts/Cargo.toml",
        "test-cases/codebase-analysis/mixed-type-import/fixture/importer.mts",
    ] {
        let report = repository_routes(&[file]);
        assert_eq!(report["fallback_triggered"], false, "{file}");
        assert_eq!(
            cargo_checks(&report),
            vec![contract.clone(), crate_suite.clone()],
            "{file}"
        );
    }

    let contract_only = repository_routes(&["crates/no-mistakes/tests/ts_facts_contract.rs"]);
    assert_eq!(contract_only["fallback_triggered"], false);
    assert_eq!(cargo_checks(&contract_only), vec![contract.clone()]);

    let adapter = repository_routes(&["crates/no-mistakes/src/diagnostics/ts_facts_hooks.rs"]);
    assert_eq!(adapter["fallback_triggered"], false);
    let adapter_checks = cargo_checks(&adapter);
    assert!(adapter_checks.contains(&contract), "{adapter_checks:?}");
}
