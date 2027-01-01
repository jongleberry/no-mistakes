use super::common::{fixture, run_json};
use serde_json::{json, Value};

fn entry<'a>(report: &'a Value, path: &str) -> &'a Value {
    report["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|file| file["path"] == path)
        .unwrap_or_else(|| panic!("{path}: {report}"))
}

#[test]
fn sibling_targets_split_for_value_and_erased_imports() {
    let root = fixture("import-target-roles").join("split");
    for importer in ["value.ts", "types.ts", "alias.ts"] {
        let runtime = importer != "types.ts";
        let resolve = run_json(&root, &["resolve-check", importer]);
        let row = &resolve["imports"][0];
        assert_eq!(row["compilerTarget"], "foo.d.ts", "{resolve}");
        assert_eq!(row.get("runtimeTarget").is_some(), runtime, "{resolve}");
        for mode in [&[][..], &["--relationship", "import"][..]] {
            let report = run_json(&root, &[&["dependencies", importer][..], mode].concat());
            assert_eq!(
                entry(&report, "foo.d.ts")["roles"],
                json!(["compiler"]),
                "{report}"
            );
            let js = entry(&report, "foo.js");
            if runtime {
                assert_eq!(js["roles"], json!(["runtime"]), "{report}");
            } else {
                assert!(js.get("roles").is_none(), "{report}");
            }
        }
    }
}

#[test]
fn sibling_targets_retain_file_and_symbol_dependents() {
    let root = fixture("import-target-roles").join("split");
    for suffix in ["", "#Count"] {
        let compiler = run_json(&root, &["dependents", &format!("foo.d.ts{suffix}")]);
        let runtime = run_json(&root, &["dependents", &format!("foo.js{suffix}")]);
        for importer in ["value.ts", "types.ts", "alias.ts"] {
            assert_eq!(
                entry(&compiler, importer)["roles"],
                json!(["compiler"]),
                "{compiler}"
            );
            let js = entry(&runtime, importer);
            if importer == "types.ts" {
                assert!(js.get("roles").is_none(), "{runtime}");
            } else {
                assert_eq!(js["roles"], json!(["runtime"]), "{runtime}");
            }
        }
    }
}

#[test]
fn json_target_roles_follow_importer_options() {
    let root = fixture("import-target-roles").join("json");
    for enabled in [false, true] {
        let options: &[&str] = if enabled {
            &["--tsconfig", "on.json"]
        } else {
            &[]
        };
        for importer in [
            "local.ts",
            "workspace.ts",
            "value.ts",
            "workspace-value.ts",
            "erased.ts",
        ] {
            let resolve = run_json(&root, &[&["resolve-check", importer][..], options].concat());
            let row = &resolve["imports"][0];
            let expected = if enabled {
                json!("data.json")
            } else {
                Value::Null
            };
            assert_eq!(row.get("compilerTarget"), Some(&expected), "{resolve}");
            let mut roles = Vec::new();
            if enabled {
                roles.push("compiler");
            }
            if matches!(importer, "value.ts" | "workspace-value.ts") {
                roles.push("runtime");
            }
            for mode in [&[][..], &["--relationship", "import"][..]] {
                if !mode.is_empty() && importer != "local.ts" {
                    continue;
                }
                let report = run_json(
                    &root,
                    &[&["dependencies", importer][..], options, mode].concat(),
                );
                // The resolver skips explicit type edges when JSON resolution is
                // disabled. A value import used as a type still has its asset edge.
                if !enabled && matches!(importer, "local.ts" | "workspace.ts") {
                    assert_eq!(report["files"], json!([]), "{report}");
                    continue;
                }
                let file = entry(&report, "data.json");
                assert_eq!(
                    file.get("roles").cloned(),
                    (!roles.is_empty()).then(|| json!(roles)),
                    "{report}"
                );
            }
        }
    }
}

#[test]
fn require_roles_follow_the_source_form_in_both_directions() {
    let root = fixture("import-target-roles").join("requires");
    let compiler = run_json(&root, &["dependents", "foo.d.ts"]);
    let runtime = run_json(&root, &["dependents", "foo.js"]);
    for (importer, typed) in [
        ("plain.ts", false),
        ("loader.ts", false),
        ("equals.ts", true),
        ("plain.js", true),
    ] {
        let resolve = run_json(&root, &["resolve-check", importer]);
        let row = resolve["imports"].as_array().unwrap().last().unwrap();
        assert_eq!(row["runtimeTarget"], "foo.js", "{resolve}");
        assert_eq!(
            row.get("compilerTarget").cloned(),
            typed.then(|| json!("foo.d.ts")),
            "{resolve}"
        );
        for mode in [&[][..], &["--relationship", "import"][..]] {
            let report = run_json(&root, &[&["dependencies", importer][..], mode].concat());
            assert_eq!(
                entry(&report, "foo.js")["roles"],
                json!(["runtime"]),
                "{report}"
            );
            let files = report["files"].as_array().unwrap();
            assert_eq!(
                files.iter().any(|file| file["path"] == "foo.d.ts"),
                typed,
                "{report}"
            );
            if typed {
                assert_eq!(entry(&report, "foo.d.ts")["roles"], json!(["compiler"]));
            }
        }
        assert_eq!(
            entry(&runtime, importer)["roles"],
            json!(["runtime"]),
            "{runtime}"
        );
        assert_eq!(
            compiler["files"]
                .as_array()
                .unwrap()
                .iter()
                .any(|file| file["path"] == importer),
            typed,
            "{compiler}"
        );
    }
}

#[test]
fn runtime_only_require_targets_include_workspace_and_json_loads() {
    let root = fixture("import-target-roles").join("requires");
    for (importer, target, compiler) in [
        ("workspace.cts", "run.js", false),
        ("json.ts", "data.json", false),
        ("json.js", "data.json", true),
    ] {
        let resolve = run_json(&root, &["resolve-check", importer]);
        let row = &resolve["imports"][0];
        assert_eq!(row["runtimeTarget"], target, "{resolve}");
        assert_eq!(row.get("compilerTarget").is_some(), compiler, "{resolve}");
        let report = run_json(&root, &["dependencies", importer]);
        let expected = if compiler {
            json!(["compiler", "runtime"])
        } else {
            json!(["runtime"])
        };
        assert_eq!(entry(&report, target)["roles"], expected, "{report}");
        assert!(
            report["files"]
                .as_array()
                .unwrap()
                .iter()
                .all(|file| file["path"] != "api.d.ts"),
            "{report}"
        );
        if importer == "workspace.cts" {
            let lazy = run_json(
                &root,
                &["dependencies", importer, "--relationship", "import"],
            );
            assert_eq!(lazy["files"].as_array().unwrap().len(), 1, "{lazy}");
            assert_eq!(entry(&lazy, target)["roles"], expected);
        }
        let reverse = run_json(&root, &["dependents", target]);
        assert_eq!(entry(&reverse, importer)["roles"], expected, "{reverse}");
    }
}

#[test]
fn excluded_importer_uses_owning_emit_options() {
    let root = fixture("import-target-roles").join("owner");
    let included = run_json(&root, &["resolve-check", "nested/included.ts"]);
    assert_eq!(
        included["imports"][0]["runtimeTarget"], "nested/model.ts",
        "{included}"
    );
    assert_eq!(
        included["imports"][1].get("compilerTarget"),
        Some(&Value::Null),
        "{included}"
    );
    let nested = run_json(&root, &["dependencies", "nested/included.ts"]);
    assert_eq!(
        entry(&nested, "nested/data.json")["roles"],
        json!(["runtime"]),
        "{nested}"
    );
    let resolve = run_json(&root, &["resolve-check", "nested/use.ts"]);
    assert!(
        resolve["imports"][0].get("runtimeTarget").is_none(),
        "{resolve}"
    );
    assert_eq!(
        resolve["imports"][1]["compilerTarget"], "nested/data.json",
        "{resolve}"
    );
    let report = run_json(&root, &["dependencies", "nested/use.ts"]);
    assert_eq!(
        entry(&report, "nested/model.ts")["roles"],
        json!(["compiler"]),
        "{report}"
    );
    assert_eq!(
        entry(&report, "nested/data.json")["roles"],
        json!(["compiler", "runtime"]),
        "{report}"
    );
}

#[test]
fn symbol_roles_describe_the_connection_between_files() {
    let root = fixture("import-target-roles").join("mixed-symbols");
    let report = run_json(&root, &["dependents", "model.ts#Shape"]);
    for file in ["user.ts", "barrel.ts", "require.ts", "dynamic.ts"] {
        assert_eq!(
            entry(&report, file)["roles"],
            json!(["compiler", "runtime"]),
            "{report}"
        );
    }
}

#[test]
fn compiler_sibling_is_not_a_forbidden_dependency_in_plain_checks() {
    let root = fixture("import-target-roles").join("split");
    let graph = run_json(&root, &["dependencies", "value.ts"]);
    assert_eq!(entry(&graph, "foo.d.ts")["roles"], json!(["compiler"]));
    let check = run_json(&root, &["check", "--config", "rules.yml"]);
    assert_eq!(check["rules"], json!([]), "{check}");
}

#[test]
fn non_source_requires_keep_runtime_targets_in_both_languages() {
    let root = fixture("import-target-roles").join("requires");
    for importer in ["asset.js", "asset.ts"] {
        let report = run_json(&root, &["resolve-check", importer]);
        let row = &report["imports"][0];
        assert_eq!(row["runtimeTarget"], "addon.node", "{report}");
        assert_eq!(
            row.get("compilerTarget"),
            (importer == "asset.js").then_some(&Value::Null),
            "{report}"
        );
    }
}

#[test]
fn jsdoc_roles_are_compiler_only() {
    let root = fixture("import-target-roles").join("jsdoc");
    let full = run_json(&root, &["dependencies", "main.js"]);
    assert_eq!(
        entry(&full, "value.js")["roles"],
        json!(["compiler", "runtime"])
    );
    for (command, source, target) in [
        ("dependencies", "main.js", "model.js"),
        ("dependents", "model.js", "main.js"),
    ] {
        for mode in [&[][..], &["--relationship", "import-type"][..]] {
            let report = run_json(&root, &[&[command, source][..], mode].concat());
            assert_eq!(
                entry(&report, target)["roles"],
                json!(["compiler"]),
                "{report}"
            );
        }
    }
    let resolve = run_json(&root, &["resolve-check", "main.js"]);
    let rows = resolve["imports"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{resolve}");
    let model = rows
        .iter()
        .find(|row| row["compilerTarget"] == "model.js")
        .unwrap();
    assert_eq!(model["kind"], "type");
    assert!(model.get("runtimeTarget").is_none());
    assert!(rows.iter().any(|row| row["runtimeTarget"] == "value.js"));
}

#[test]
fn dependent_roles_do_not_reload_unrelated_template_options() {
    let root = fixture("import-target-roles").join("scope");
    let output = super::common::run_in(&root, &["dependents", "packages/app/main.ts", "--json"]);
    super::common::assert_success(&output);
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        !stderr.contains("extends npm package '@example/missing"),
        "{stderr}"
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        report["tsconfig_provenance"][0]["config"],
        "config/tsconfig.app.json"
    );
    assert!(report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["kind"] == "invalid-extends"));
}

#[test]
fn parity_across_output_formats() {
    use super::common::{assert_success, run_in, stdout};
    use std::collections::BTreeSet;
    let root = fixture("import-target-roles").join("split");
    for (query, file) in [("dependencies", "value.ts"), ("dependents", "foo.d.ts")] {
        let paths = |report: Value| -> BTreeSet<String> {
            report["files"]
                .as_array()
                .unwrap()
                .iter()
                .map(|entry| entry["path"].as_str().unwrap().to_owned())
                .collect()
        };
        let expected = paths(run_json(&root, &[query, file]));
        assert!(!expected.is_empty());
        for format in ["paths", "md", "human", "yml"] {
            let output = run_in(&root, &[query, file, "--root", ".", "--format", format]);
            assert_success(&output);
            let text = stdout(&output);
            let actual = match format {
                "yml" => paths(serde_yaml::from_str(&text).unwrap()),
                "md" => text
                    .lines()
                    .filter_map(|line| line.trim().strip_prefix("- `"))
                    .map(|path| path.trim_end_matches('`').to_owned())
                    .collect(),
                "human" => text
                    .lines()
                    .skip(1)
                    .map(|line| line.trim().to_owned())
                    .collect(),
                _ => text.lines().map(str::to_owned).collect(),
            };
            assert_eq!(actual, expected, "{query} {format}");
        }
    }
}

#[test]
fn parity_across_import_forms_and_emit_modes() {
    let root = fixture("import-target-roles").join("parity");
    for verbatim in [false, true] {
        let config = if verbatim {
            "verbatim.json"
        } else {
            "tsconfig.json"
        };
        let query =
            |command: &str, file: &str| run_json(&root, &[command, file, "--tsconfig", config]);
        for (importer, target, compiler, runtime) in [
            ("value.ts", "model.ts", true, true),
            ("type.ts", "model.ts", true, false),
            ("inline.ts", "model.ts", true, false),
            ("erased.ts", "model.ts", true, verbatim),
            ("export-type.ts", "model.ts", true, false),
            ("export.ts", "model.ts", true, true),
            ("equals.ts", "model.ts", true, verbatim),
            ("require.ts", "model.ts", false, true),
            ("require.js", "model.ts", true, true),
            ("inline.js", "model.ts", true, false),
            ("clause.js", "model.ts", true, false),
            ("json.ts", "data.json", true, true),
            ("alias.ts", "data.json", true, verbatim),
            ("json-type.ts", "data.json", true, false),
            ("json-used.ts", "data.json", true, true),
            ("json-call.ts", "data.json", false, true),
            ("json-call.js", "data.json", true, true),
            ("ambient.ts", "data.json", true, false),
        ] {
            let resolve = query("resolve-check", importer);
            let rows = resolve["imports"].as_array().unwrap();
            assert!(!rows.is_empty(), "{config} {resolve}");
            let mut roles = Vec::new();
            for (role, present) in [("compiler", compiler), ("runtime", runtime)] {
                for row in rows {
                    assert_eq!(
                        row.get(format!("{role}Target")).and_then(Value::as_str),
                        present.then_some(target),
                        "{config} {resolve}"
                    );
                }
                if present {
                    roles.push(role);
                }
            }
            let forward = query("dependencies", importer);
            assert_eq!(forward["files"].as_array().unwrap().len(), 1, "{forward}");
            let reverse = query("dependents", target);
            for edge in [entry(&forward, target), entry(&reverse, importer)] {
                assert_eq!(edge["roles"], json!(roles), "{config} {importer} {edge}");
            }
        }
    }
}

#[test]
fn parity_unresolved_jsdoc_fails_the_cli() {
    let root = fixture("import-target-roles").join("parity");
    let output = super::common::run_in(
        &root,
        &["resolve-check", "--root", ".", "--json", "stale.js"],
    );
    assert_eq!(output.status.code(), Some(1));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["allResolve"], false);
    assert_eq!(report["imports"][0]["kind"], "type");
    assert_eq!(report["imports"][0]["status"], "unresolved");
}
