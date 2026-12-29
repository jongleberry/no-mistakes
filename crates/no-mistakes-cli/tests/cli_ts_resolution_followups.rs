use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

fn run_json(args: &[&str]) -> (i32, Value) {
    let mut full = vec!["--lock-timeout", "0"];
    full.extend_from_slice(args);
    let output = run(&full);
    let code = output.status.code().unwrap_or(-1);
    let out = stdout(&output);
    let parsed: Value = serde_json::from_str(&out).unwrap_or_else(|err| {
        panic!(
            "invalid JSON ({err}) for args {args:?}\nstdout: {out}\nstderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    });
    (code, parsed)
}

fn find_import<'a>(report: &'a Value, specifier: &str) -> &'a Value {
    report["imports"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["specifier"] == specifier)
        .unwrap_or_else(|| panic!("missing import row for {specifier}: {report}"))
}

#[test]
fn nested_package_json_stops_root_package_resolution() {
    let root = fixture("ts-root-package-nested-boundary");
    let root_s = root.to_str().unwrap();

    let (code, nested) = run_json(&[
        "resolve-check",
        "--root",
        root_s,
        "nested/src/app.ts",
        "--format",
        "json",
    ]);
    assert_eq!(code, 0, "{nested}");
    assert_eq!(nested["allResolve"], true);
    for spec in ["#local", "#missing", "root-pkg/sub"] {
        assert_eq!(find_import(&nested, spec)["status"], "external", "{nested}");
    }

    let (empty_code, empty) = run_json(&[
        "resolve-check",
        "--root",
        root_s,
        "nested-empty/src/app.ts",
        "--format",
        "json",
    ]);
    assert_eq!(empty_code, 0, "{empty}");
    for spec in ["#local", "root-pkg"] {
        assert_eq!(find_import(&empty, spec)["status"], "external", "{empty}");
    }

    let (root_code, root_report) = run_json(&[
        "resolve-check",
        "--root",
        root_s,
        "src/root-entry.ts",
        "--format",
        "json",
    ]);
    assert_eq!(root_code, 0, "{root_report}");
    assert_eq!(
        find_import(&root_report, "#local")["resolved"],
        "src/root-local.ts"
    );
    assert_eq!(
        find_import(&root_report, "root-pkg/sub")["resolved"],
        "src/sub.ts"
    );

    let (dep_code, dep) = run_json(&[
        "dependents",
        "--root",
        root_s,
        "src/root-local.ts",
        "--format",
        "json",
    ]);
    assert_eq!(dep_code, 0, "{dep}");
    let dep_files: Vec<&str> = dep["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(dep_files, vec!["src/root-entry.ts"]);
}

#[test]
fn cjs_split_fixtures_replacement_properties_and_rebinding() {
    let root = fixture("ts-cjs-namespace-symbols");
    let root_s = root.to_str().unwrap();
    let (code, syms) = run_json(&[
        "symbols",
        "--root",
        root_s,
        "--include",
        "both",
        "cjs-obj.js",
        "cjs-props.js",
        "cjs-rebind.js",
        "chain.js",
        "replace.js",
        "--format",
        "json",
    ]);
    assert_eq!(code, 0, "{syms}");
    let files = syms["files"].as_array().unwrap();
    let names = |file: &str| -> Vec<&str> {
        files.iter().find(|f| f["path"] == file).unwrap()["exports"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["name"].as_str().unwrap())
            .collect()
    };
    assert_eq!(names("cjs-obj.js"), vec!["usedFn", "deadConst", "aliased"]);
    assert_eq!(
        names("cjs-props.js"),
        vec!["stubbed", "named", "reexported"]
    );
    let props_exports = files.iter().find(|f| f["path"] == "cjs-props.js").unwrap()["exports"]
        .as_array()
        .unwrap();
    assert_eq!(props_exports[0]["kind"], "const");
    assert_eq!(props_exports[0]["line"], 11);
    assert_eq!(props_exports[1]["kind"], "function");
    assert_eq!(names("cjs-rebind.js"), vec!["kept", "attached", "rebound"]);
    assert_eq!(names("chain.js"), vec!["seed", "sprout"]);
    assert_eq!(names("replace.js"), vec!["bud", "leaf"]);

    for file in ["cjs-obj.js", "cjs-props.js", "cjs-rebind.js"] {
        let (_, dead) = run_json(&["dead-exports", "--root", root_s, file, "--format", "json"]);
        assert_eq!(dead["partial"], false, "{file}: {dead}");
        assert_eq!(dead["incompleteFiles"], json!([]), "{file}: {dead}");
    }
}

#[test]
fn cjs_incomplete_exports_mark_queries_partial_and_counter_stays_complete() {
    let root = fixture("ts-cjs-incomplete-exports");
    let root_s = root.to_str().unwrap();

    let (sc, spread_syms) = run_json(&[
        "symbols",
        "--root",
        root_s,
        "--include",
        "exports",
        "spread-only.cjs",
        "spread-mixed.cjs",
        "--format",
        "json",
    ]);
    assert_eq!(sc, 0, "{spread_syms}");
    let file = |path: &str| {
        spread_syms["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["path"] == path)
            .unwrap_or_else(|| panic!("missing {path}: {spread_syms}"))
    };
    let spread_only = file("spread-only.cjs");
    assert!(spread_only.get("exports").is_none(), "{spread_syms}");
    let spread_mixed = file("spread-mixed.cjs");
    assert_eq!(spread_mixed["exports"].as_array().unwrap().len(), 1);
    assert_eq!(spread_mixed["exports"][0]["name"], "keep");

    for file in [
        "assign.cjs",
        "define-prop.cjs",
        "computed-key.cjs",
        "block-assign.cjs",
        "spread-only.cjs",
        "spread-mixed.cjs",
    ] {
        for subcmd in ["dead-exports", "exports-of", "importers"] {
            let (_, report) = run_json(&[subcmd, "--root", root_s, file, "--format", "json"]);
            assert_eq!(report["partial"], true, "{subcmd} {file}: {report}");
            let incomplete = report["incompleteFiles"].as_array().unwrap();
            assert!(
                incomplete
                    .iter()
                    .any(|item| item["file"] == file && item["reason"] == "incomplete-cjs-exports"),
                "{subcmd} {file}: {report}"
            );
        }
    }

    let (_, no_imp) = run_json(&[
        "exports-of",
        "--root",
        root_s,
        "spread-only.cjs",
        "--no-importers",
        "--format",
        "json",
    ]);
    assert!(no_imp.get("partial").is_none(), "{no_imp}");
    assert!(no_imp.get("incompleteFiles").is_none(), "{no_imp}");

    let counter = fixture("ts-cjs-complete-counter");
    let counter_s = counter.to_str().unwrap();
    for file in ["tsc-esmodule.cjs", "shadowed-local.cjs"] {
        for subcmd in ["dead-exports", "exports-of", "importers"] {
            let (_, report) = run_json(&[subcmd, "--root", counter_s, file, "--format", "json"]);
            assert_eq!(report["partial"], false, "{subcmd} {file}: {report}");
            assert_eq!(
                report["incompleteFiles"],
                json!([]),
                "{subcmd} {file}: {report}"
            );
        }
    }
}

#[test]
fn dynamic_created_require_includes_root_package_scope() {
    let root = fixture("ts-root-created-require-dynamic");
    let root_s = root.to_str().unwrap();
    for (target, expected) in [
        ("src/target.cjs", json!(["src/loader.mts"])),
        ("src/target.mjs", json!([])),
        ("src/other.cjs", json!([])),
    ] {
        let (code, report) = run_json(&["importers", "--root", root_s, target, "--format", "json"]);
        assert_eq!(code, 0, "{target}: {report}");
        assert_eq!(report["directImporters"], expected, "{target}: {report}");
        assert_eq!(report["partial"], false, "{target}: {report}");
    }
}
