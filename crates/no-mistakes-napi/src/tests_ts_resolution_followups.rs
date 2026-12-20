use super::queries::{
    dead_exports_json_impl, exports_of_json_impl, importers_json_impl, resolve_check_json_impl,
};
use super::tests_ts_resolution_symbols::{call_json, find_row, fixture_dir};
use super::{dependents_json_impl, symbols_json_impl};
use serde_json::{json, Value};
use std::path::PathBuf;

#[test]
fn napi_7997_nested_boundary_cjs_replacement_incomplete_and_dynamic_root_parity() {
    use no_mistakes::codebase::queries::{dead_exports, exports_of, importers, resolve_check};

    let nested = fixture_dir("ts-root-package-nested-boundary");
    let nested_path = PathBuf::from(&nested);
    for file in [
        "nested/src/app.ts",
        "nested-empty/src/app.ts",
        "src/root-entry.ts",
    ] {
        let napi = call_json(
            resolve_check_json_impl,
            json!({ "file": file, "root": nested }),
        );
        let cli: Value = serde_json::from_str(
            &resolve_check::run_json(resolve_check::ResolveCheckArgs {
                files: vec![file.into()],
                root: Some(nested_path.clone()),
                tsconfig: None,
                format: None,
                json: true,
            })
            .unwrap(),
        )
        .unwrap();
        assert_eq!(napi, cli, "resolve-check parity for {file}");
    }
    let nested_dep = call_json(
        dependents_json_impl,
        json!({ "files": ["src/root-local.ts"], "root": nested }),
    );
    let dep_files: Vec<&str> = nested_dep["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(dep_files, vec!["src/root-entry.ts"]);

    let cjs_root = fixture_dir("ts-cjs-namespace-symbols");
    let cjs_path = PathBuf::from(&cjs_root);
    let cjs_syms = call_json(
        symbols_json_impl,
        json!({ "files": ["cjs-obj.js", "cjs-props.js", "cjs-rebind.js"], "root": cjs_root, "include": "both" }),
    );
    let obj_exports: Vec<&str> = find_row(&cjs_syms["files"], "path", "cjs-obj.js")["exports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert_eq!(obj_exports, vec!["usedFn", "deadConst", "aliased"]);
    let rebind_exports: Vec<&str> = find_row(&cjs_syms["files"], "path", "cjs-rebind.js")
        ["exports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert_eq!(rebind_exports, vec!["kept", "attached", "rebound"]);
    let dead_napi = call_json(
        dead_exports_json_impl,
        json!({ "file": "cjs-obj.js", "root": cjs_root }),
    );
    let dead_cli: Value = serde_json::from_str(
        &dead_exports::run_json(dead_exports::DeadExportsArgs {
            file: "cjs-obj.js".into(),
            names: vec![],
            root: Some(cjs_path),
            tsconfig: None,
            format: None,
            json: true,
        })
        .unwrap(),
    )
    .unwrap();
    assert_eq!(dead_napi, dead_cli);

    let inc_root = fixture_dir("ts-cjs-incomplete-exports");
    let inc_path = PathBuf::from(&inc_root);
    for file in ["assign.cjs", "spread-only.cjs", "spread-mixed.cjs"] {
        let d_napi = call_json(
            dead_exports_json_impl,
            json!({ "file": file, "root": inc_root }),
        );
        let d_cli: Value = serde_json::from_str(
            &dead_exports::run_json(dead_exports::DeadExportsArgs {
                file: file.into(),
                names: vec![],
                root: Some(inc_path.clone()),
                tsconfig: None,
                format: None,
                json: true,
            })
            .unwrap(),
        )
        .unwrap();
        assert_eq!(d_napi, d_cli, "dead-exports parity {file}");
        assert_eq!(d_napi["partial"], true, "{file}");

        let e_napi = call_json(
            exports_of_json_impl,
            json!({ "file": file, "root": inc_root }),
        );
        let e_cli: Value = serde_json::from_str(
            &exports_of::run_json(exports_of::ExportsOfArgs {
                file: file.into(),
                root: Some(inc_path.clone()),
                tsconfig: None,
                no_importers: false,
                format: None,
                json: true,
            })
            .unwrap(),
        )
        .unwrap();
        assert_eq!(e_napi, e_cli, "exports-of parity {file}");
    }
    let e_no_imp = call_json(
        exports_of_json_impl,
        json!({ "file": "spread-only.cjs", "root": inc_root, "noImporters": true }),
    );
    assert!(e_no_imp.get("partial").is_none());

    let dyn_root = fixture_dir("ts-root-created-require-dynamic");
    let dyn_path = PathBuf::from(&dyn_root);
    for target in ["src/target.cjs", "src/target.mjs", "src/other.cjs"] {
        let i_napi = call_json(
            importers_json_impl,
            json!({ "file": target, "root": dyn_root }),
        );
        let i_cli: Value = serde_json::from_str(
            &importers::run_json(importers::ImportersArgs {
                file: target.into(),
                tests: false,
                root: Some(dyn_path.clone()),
                tsconfig: None,
                format: None,
                json: true,
            })
            .unwrap(),
        )
        .unwrap();
        assert_eq!(i_napi, i_cli, "importers parity {target}");
    }
    let target_imp = call_json(
        importers_json_impl,
        json!({ "file": "src/target.cjs", "root": dyn_root }),
    );
    assert_eq!(target_imp["directImporters"], json!(["src/loader.mts"]));
}
