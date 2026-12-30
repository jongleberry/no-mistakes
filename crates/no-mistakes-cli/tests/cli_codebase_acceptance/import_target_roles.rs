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
