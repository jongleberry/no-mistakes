use super::common::{file_paths, fixture, run_json};

fn dependency_paths(mode: &str) -> Vec<String> {
    let root = fixture("workspace-main-field").join(mode);
    let report = run_json(&root, &["dependencies", "main.ts"]);
    file_paths(&report)
}

fn assert_common_typescript_entries(paths: &[String]) {
    for expected in [
        "packages/both/other.js",
        "packages/types/other.js",
        "packages/main-fallback/other.js",
        "packages/types-versions/other.js",
        "packages/typings/other.js",
        "packages/main-only/index.js",
        "packages/both/index.js",
        "packages/types/types.d.ts",
        "packages/types-only/index.d.ts",
        "packages/main-fallback/index.js",
        "packages/types-versions/selected.d.ts",
        "packages/typings/typings.d.ts",
    ] {
        assert!(
            paths.iter().any(|path| path == expected),
            "missing {expected} in {paths:?}"
        );
    }
    for rejected in [
        "packages/module-only/other.js",
        "packages/exact-extensionless/exact",
        "packages/exact-extensionless/other.js",
        "packages/types-versions/types.d.ts",
        "packages/typings/types.d.ts",
    ] {
        assert!(
            !paths.iter().any(|path| path == rejected),
            "unexpected runtime module entry {rejected} in {paths:?}"
        );
    }
}

#[test]
fn workspace_package_entries_follow_typescript_bundler_resolution() {
    for mode in ["bundler", "node16", "nodenext"] {
        let paths = dependency_paths(mode);
        assert_common_typescript_entries(&paths);
        for expected in [
            "packages/exports-both/exported.js",
            "packages/exports-conditional/types.d.ts",
            if mode == "bundler" {
                "packages/exports-conditional/esm.js"
            } else {
                "packages/exports-conditional/cjs.js"
            },
        ] {
            assert!(
                paths.iter().any(|path| path == expected),
                "{mode}: missing {expected} in {paths:?}"
            );
        }
        let (mode_types, other_types) = if mode == "bundler" {
            (
                "packages/exports-mode/import-types.d.ts",
                "packages/exports-mode/require-types.d.ts",
            )
        } else {
            (
                "packages/exports-mode/require-types.d.ts",
                "packages/exports-mode/import-types.d.ts",
            )
        };
        assert!(
            paths.iter().any(|path| path == mode_types),
            "{mode}: missing {mode_types} in {paths:?}"
        );
        for rejected in [
            "packages/exports-both/index.js",
            if mode == "bundler" {
                "packages/exports-conditional/cjs.js"
            } else {
                "packages/exports-conditional/esm.js"
            },
            "packages/exports-mode/esm.js",
            "packages/exports-mode/cjs.js",
            other_types,
        ] {
            assert!(
                !paths.iter().any(|path| path == rejected),
                "{mode}: unexpected non-TypeScript entry {rejected} in {paths:?}"
            );
        }
    }
}

#[test]
fn workspace_package_entries_follow_typescript_node10_resolution() {
    let paths = dependency_paths("node10");
    assert_common_typescript_entries(&paths);
    for expected in [
        "packages/exports-both/index.js",
        "packages/exports-both/exported.js",
        "packages/exports-conditional/esm.js",
        "packages/exports-conditional/index.js",
        "packages/exports-mode/index.js",
    ] {
        assert!(
            paths.iter().any(|path| path == expected),
            "missing {expected} in {paths:?}"
        );
    }
    for rejected in [
        "packages/exports-conditional/types.d.ts",
        "packages/exports-mode/import-types.d.ts",
        "packages/exports-mode/require-types.d.ts",
    ] {
        assert!(
            !paths.iter().any(|path| path == rejected),
            "unexpected exports-selected entry {rejected} in {paths:?}"
        );
    }
}

#[test]
fn bundler_keeps_main_and_default_alongside_runtime_entries() {
    assert_eq!(
        dependency_paths("conditions"),
        [
            "packages/cedar/index.js",
            "packages/cedar/other.js",
            "plain.ts",
            "sync.ts"
        ]
    );
}

#[test]
fn require_keeps_the_node_module_sync_condition() {
    let root = fixture("workspace-main-field").join("conditions");
    let report = run_json(&root, &["resolve-check", "runtime.cts"]);
    assert_eq!(report["imports"][0]["resolved"], "sync.ts");
}

#[test]
fn later_null_preserves_an_existing_types_export() {
    let root = fixture("workspace-main-field").join("review");
    let report = run_json(&root, &["dependencies", "guarded.ts"]);
    assert_eq!(file_paths(&report), ["packages/guarded/index.d.ts"]);
}

#[test]
fn legacy_indexes_precede_javascript_files() {
    let root = fixture("workspace-main-field").join("review");
    let report = run_json(&root, &["dependencies", "legacy.ts"]);
    assert_eq!(
        file_paths(&report),
        [
            "packages/legacy/index.d.ts",
            "packages/legacy/lib.js",
            "packages/legacy/lib/index.d.ts",
            "packages/legacy/lib/main.js"
        ]
    );
}

fn findings(config: &str, rule: &str) -> Vec<serde_json::Value> {
    let root = fixture("workspace-main-field").join("review");
    let output = super::common::run_in(&root, &["check", "--config", config, "--json"]);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["rule"] == rule)
        .cloned()
        .collect()
}

#[test]
fn flow_keeps_source_aliases_and_loads_runtime_registrars() {
    let results = findings("flow.yml", "playwright-test-flow");
    for file in [
        "tests/alias.spec.ts",
        "tests/dual.spec.ts",
        "tests/declared.spec.ts",
    ] {
        assert!(
            results.iter().any(|item| item["file"] == file),
            "{file}: {results:?}"
        );
    }
}

#[test]
fn flow_preserves_forbidden_workspace_dependencies() {
    let expected = findings("base.yml", "forbidden-dependencies");
    assert_eq!(expected.len(), 1, "{expected:?}");
    assert_eq!(expected[0]["target"], "packages/dual/main.js");
    assert_eq!(findings("flow.yml", "forbidden-dependencies"), expected);
}

#[test]
fn module_only_package_has_no_typescript_importers() {
    let root = fixture("workspace-main-field").join("bundler");
    let report = run_json(&root, &["importers", "packages/module-only/other.js"]);
    assert_eq!(report["directImporters"], serde_json::json!([]), "{report}");
}

#[test]
fn unbuilt_workspace_declarations_do_not_create_runner_alias_uncertainty() {
    for case in [
        "digest",
        "digest-declared",
        "digest-projects",
        "digest-projects-source",
    ] {
        let root = fixture("workspace-main-field").join(case);
        let report = run_json(&root, &["check"]);
        assert_eq!(report["rules"], serde_json::json!([]), "{case}: {report}");
        assert!(report.get("incomplete").is_none(), "{case}: {report}");
    }
}

#[test]
fn value_imports_reach_runtime_dependencies_and_declarations() {
    let root = fixture("workspace-main-field").join("value-runtime");
    let report = run_json(&root, &["dependencies", "app/main.ts"]);
    let files = file_paths(&report);
    for package in ["plain", "conditional"] {
        for entry in ["index.d.ts", "index.js", "private.js"] {
            let path = format!("packages/{package}/{entry}");
            assert!(files.contains(&path), "{path}: {report}");
        }
    }
    assert!(files.contains(&"packages/erased/index.d.ts".to_owned()));
    assert!(!files.contains(&"packages/erased/index.js".to_owned()));
}

#[test]
fn workspace_entry_importers_include_value_reads_only_at_runtime() {
    let root = fixture("workspace-main-field").join("value-runtime");
    for package in ["plain", "conditional", "erased"] {
        for entry in ["index.js", "index.d.ts"] {
            let path = format!("packages/{package}/{entry}");
            let report = run_json(&root, &["importers", &path]);
            let expected = if package == "erased" && entry == "index.js" {
                serde_json::json!([])
            } else {
                serde_json::json!(["app/main.ts"])
            };
            assert_eq!(report["directImporters"], expected, "{report}");
        }
    }
}

#[test]
fn forbidden_dependencies_crosses_workspace_declarations() {
    let root = fixture("workspace-main-field").join("value-runtime");
    let output = super::common::run_in(&root, &["check", "--json"]);
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let targets: Vec<_> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| &item["target"])
        .collect();
    assert_eq!(
        targets,
        [
            "packages/conditional/private.js",
            "packages/plain/private.js"
        ],
        "{report}"
    );
}

#[test]
fn node10_uses_versioned_root_and_subpath_despite_exports() {
    let root = fixture("workspace-main-field").join("node10-versions");
    for importer in ["app/types.ts", "app/main.ts"] {
        let report = run_json(&root, &["dependencies", importer]);
        for entry in ["index.d.ts", "sub.d.ts"] {
            let path = format!("packages/petal/dist/{entry}");
            assert!(file_paths(&report).contains(&path), "{report}");
            let reverse = run_json(&root, &["importers", &path]);
            assert_eq!(
                reverse["directImporters"],
                serde_json::json!(["app/main.ts", "app/types.ts"])
            );
        }
    }
}

#[test]
fn graph_edges_label_compiler_and_runtime_roles_in_full_and_lazy_walks() {
    let root = fixture("workspace-main-field").join("conditions");
    let expected = serde_json::json!([
        {"path": "packages/cedar/index.js", "depth": 1, "via": ["import", "workspace"], "roles": ["compiler"]},
        {"path": "packages/cedar/other.js", "depth": 1, "via": ["import", "workspace"], "roles": ["runtime"]},
        {"path": "plain.ts", "depth": 1, "via": ["import", "workspace"], "roles": ["compiler"]},
        {"path": "sync.ts", "depth": 1, "via": ["import", "workspace"], "roles": ["runtime"]}
    ]);
    let full = run_json(&root, &["dependencies", "main.ts", "--depth", "1"]);
    assert_eq!(full["files"], expected, "{full}");
    let lazy = run_json(
        &root,
        &[
            "dependencies",
            "main.ts",
            "--depth",
            "1",
            "--relationship",
            "import",
        ],
    );
    let lazy_expected = serde_json::json!([
        {"path": "packages/cedar/index.js", "depth": 1, "via": ["import"], "roles": ["compiler"]},
        {"path": "packages/cedar/other.js", "depth": 1, "via": ["import"], "roles": ["runtime"]},
        {"path": "plain.ts", "depth": 1, "via": ["import"], "roles": ["compiler"]},
        {"path": "sync.ts", "depth": 1, "via": ["import"], "roles": ["runtime"]}
    ]);
    assert_eq!(lazy["files"], lazy_expected, "{lazy}");
    let rev_plain = run_json(&root, &["dependents", "plain.ts", "--depth", "1"]);
    assert_eq!(rev_plain["files"][0]["path"], "main.ts");
    assert_eq!(
        rev_plain["files"][0]["roles"],
        serde_json::json!(["compiler"])
    );
    let rev_sync = run_json(&root, &["dependents", "sync.ts", "--depth", "1"]);
    let sync_main = rev_sync["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["path"] == "main.ts")
        .unwrap();
    assert_eq!(sync_main["roles"], serde_json::json!(["runtime"]));
}

#[test]
fn import_target_roles_fixtures_distinguish_splits_and_assets() {
    let base = fixture("import-target-roles");
    let cond_decl = run_json(
        &base.join("conditional-decl"),
        &["dependencies", "main.js", "--depth", "1"],
    );
    assert_eq!(
        cond_decl["files"],
        serde_json::json!([
            {"path": "api.d.ts", "depth": 1, "via": ["import", "workspace"], "roles": ["compiler"]},
            {"path": "run.js", "depth": 1, "via": ["import", "workspace"], "roles": ["runtime"]}
        ])
    );
    let cond_src = run_json(
        &base.join("conditional-source"),
        &["dependencies", "main.js", "--depth", "1"],
    );
    assert_eq!(
        cond_src["files"],
        serde_json::json!([
            {"path": "api.js", "depth": 1, "via": ["import", "workspace"], "roles": ["compiler"]},
            {"path": "run.js", "depth": 1, "via": ["import", "workspace"], "roles": ["runtime"]}
        ])
    );
    let assets = run_json(
        &base.join("assets"),
        &["dependencies", "main.ts", "--depth", "1"],
    );
    for path in ["example.js", "site.css"] {
        let entry = assets["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["path"] == path)
            .unwrap();
        assert!(entry.get("roles").is_none(), "{entry}");
    }
    let sibling = run_json(
        &base.join("sibling-decl"),
        &["dependencies", "main.ts", "--depth", "1"],
    );
    assert_eq!(
        sibling["files"],
        serde_json::json!([
            {"path": "declruntime.d.ts", "depth": 1, "via": ["import", "type-import"], "roles": ["compiler"]},
            {"path": "declruntime.js", "depth": 1, "via": ["import"], "roles": ["runtime"]},
            {"path": "plain.js", "depth": 1, "via": ["import"], "roles": ["compiler", "runtime"]}
        ])
    );
}

#[test]
fn graph_edges_label_vitest_aliases_at_runtime_in_both_directions() {
    let root = fixture("newest-tool-versions").join("alias");
    for (command, start, target) in [
        ("dependencies", "a.test.ts", "value.ts"),
        ("dependents", "value.ts", "a.test.ts"),
    ] {
        let report = run_json(&root, &[command, start, "--depth", "1"]);
        let entry = report["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["path"] == target)
            .unwrap_or_else(|| panic!("{report}"));
        assert_eq!(entry["via"], serde_json::json!(["import"]));
        assert_eq!(entry["roles"], serde_json::json!(["runtime"]), "{report}");
    }
}

#[test]
fn import_target_roles_erasure_matches_resolve_check() {
    let root = fixture("import-target-roles").join("erasure");
    for verbatim in [false, true] {
        let config: &[&str] = if verbatim {
            &["--tsconfig", "verbatim.json"]
        } else {
            &[]
        };
        let resolve = run_json(&root, &[&["resolve-check", "main.ts"][..], config].concat());
        let reverse = run_json(&root, &[&["dependents", "shape.ts"][..], config].concat());
        for mode in [&[][..], &["--relationship", "import"][..]] {
            let report = run_json(
                &root,
                &[&["dependencies", "main.ts"][..], mode, config].concat(),
            );
            let files = report["files"].as_array().unwrap();
            let mut paths = vec!["shape.ts", "label.ts"];
            if mode.is_empty() {
                paths.push("limit.ts");
            }
            assert_eq!(files.len(), paths.len(), "{report}");
            for path in paths {
                let entry = files.iter().find(|file| file["path"] == path).unwrap();
                let row = resolve["imports"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|row| row["compilerTarget"] == path)
                    .unwrap_or_else(|| panic!("{resolve}"));
                let runtime = verbatim && path != "label.ts";
                assert_eq!(row.get("runtimeTarget").is_some(), runtime, "{resolve}");
                let expected = if runtime {
                    serde_json::json!(["compiler", "runtime"])
                } else {
                    serde_json::json!(["compiler"])
                };
                assert_eq!(entry["roles"], expected, "{report}");
                if path == "shape.ts" {
                    assert_eq!(reverse["files"][0]["roles"], expected, "{reverse}");
                }
            }
        }
    }
}

#[test]
fn symbol_roles_through_named_and_star_barrels() {
    let root = fixture("import-target-roles").join("barrels");
    let report = run_json(&root, &["dependents", "price.ts#price"]);
    let files = report["files"].as_array().unwrap();
    for (path, depth) in [
        ("first.ts", 1),
        ("second.ts", 1),
        ("user.ts", 1),
        ("types.ts", 1),
        ("side.ts", 2),
    ] {
        let entry = files
            .iter()
            .find(|file| file["path"] == path)
            .unwrap_or_else(|| panic!("{report}"));
        assert_eq!(entry["depth"], depth, "{report}");
        let expected = if path == "types.ts" {
            serde_json::json!(["compiler"])
        } else {
            serde_json::json!(["compiler", "runtime"])
        };
        assert_eq!(entry["roles"], expected, "{report}");
    }
}

#[test]
fn unbuilt_main_keeps_runtime_importers_without_inventing_a_compiler_target() {
    let root = fixture("workspace-dist-runtime");
    let source = "packages/utils/src/index.ts";
    let main = "apps/web/main.ts";
    let reverse = run_json(&root, &["importers", source]);
    assert_eq!(reverse["directImporters"], serde_json::json!([main]));
    let forward = run_json(&root, &["dependencies", main]);
    assert_eq!(forward["files"][0]["path"], source);
    assert_eq!(forward["files"][0]["roles"], serde_json::json!(["runtime"]));
    let args = ["dependents", "--symbols", &format!("{source}#value")];
    assert_eq!(file_paths(&run_json(&root, &args)), [main]);
    let args = ["importers", "packages/exact-extensionless/other.js"];
    for mode in ["bundler", "node10"] {
        let root = fixture("workspace-main-field").join(mode);
        let other = run_json(&root, &args);
        assert_eq!(other["directImporters"], serde_json::json!([]));
    }
}
