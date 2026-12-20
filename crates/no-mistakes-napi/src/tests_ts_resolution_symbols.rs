use super::queries::{dead_exports_json_impl, exports_of_json_impl, resolve_check_json_impl};
use super::{dependents_json_impl, symbols_json_impl};
use serde_json::{json, Value};
use std::path::PathBuf;

pub(super) fn fixture_dir(name: &str) -> String {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
    .display()
    .to_string()
}

pub(super) fn call_json(f: fn(Value) -> napi::Result<String>, options: Value) -> Value {
    let raw = f(crate::options::test_json_arg(options.to_string())).unwrap();
    serde_json::from_str(&raw).unwrap()
}

pub(super) fn find_row<'a>(rows: &'a Value, key: &str, expected: &str) -> &'a Value {
    rows.as_array()
        .unwrap()
        .iter()
        .find(|row| row[key] == expected)
        .unwrap_or_else(|| panic!("missing row {key}={expected}: {rows}"))
}

#[test]
fn napi_root_package_jsconfig_and_query_suffix_parity() {
    let root_pkg = fixture_dir("ts-root-package-imports");
    let rc = call_json(
        resolve_check_json_impl,
        json!({ "file": "src/entry.ts", "root": root_pkg }),
    );
    assert_eq!(
        find_row(&rc["imports"], "specifier", "#utils/helper")["resolved"],
        "src/utils/helper.ts"
    );
    assert_eq!(
        find_row(&rc["imports"], "specifier", "single-pkg")["resolved"],
        "src/index.ts"
    );
    assert_eq!(
        find_row(&rc["imports"], "specifier", "single-pkg/sub")["resolved"],
        "src/sub.ts"
    );
    assert_eq!(
        find_row(&rc["imports"], "specifier", "#ext")["status"],
        "external"
    );
    assert_eq!(
        find_row(&rc["imports"], "specifier", "#missing")["status"],
        "unresolved"
    );

    let js_root = fixture_dir("ts-jsconfig-aliases");
    let js_dep = call_json(
        dependents_json_impl,
        json!({ "files": ["src/util.js"], "root": js_root }),
    );
    assert_eq!(js_dep["tsconfig_provenance"][0]["config"], "jsconfig.json");
    let js_files: Vec<&str> = js_dep["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert!(js_files.contains(&"src/app.js"));

    let q_root = fixture_dir("ts-query-suffix-imports");
    let q_rc = call_json(
        resolve_check_json_impl,
        json!({ "file": "src/entry.ts", "root": q_root }),
    );
    assert_eq!(
        find_row(&q_rc["imports"], "specifier", "./styles.css?inline")["resolved"],
        "src/styles.css"
    );
    assert_eq!(
        find_row(&q_rc["imports"], "specifier", "@/assets/font.woff2?url")["resolved"],
        "src/assets/font.woff2"
    );
    assert_eq!(
        find_row(&q_rc["imports"], "specifier", "#local/util")["resolved"],
        "src/util.ts"
    );
    assert_eq!(
        find_row(&q_rc["imports"], "specifier", "./missing.css?inline")["status"],
        "unresolved"
    );
}

#[test]
fn napi_cjs_symbols_dead_exports_and_workspace_reexport_exports_of() {
    let cjs_root = fixture_dir("ts-cjs-namespace-symbols");
    let syms = call_json(
        symbols_json_impl,
        json!({
            "files": ["cjs-obj.js", "ns-and-overloads.ts", "legacy.ts"],
            "root": cjs_root,
            "include": "both",
        }),
    );
    let cjs_exports = &find_row(&syms["files"], "path", "cjs-obj.js")["exports"];
    assert_eq!(find_row(cjs_exports, "name", "usedFn")["name"], "usedFn");
    let ns_exports = &find_row(&syms["files"], "path", "ns-and-overloads.ts")["exports"];
    assert_eq!(find_row(ns_exports, "name", "Api")["name"], "Api");
    assert_eq!(
        ns_exports
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["name"] == "overloaded")
            .count(),
        1
    );

    let dead = call_json(
        dead_exports_json_impl,
        json!({ "file": "cjs-obj.js", "root": cjs_root }),
    );
    assert_eq!(dead["anyDead"], true);
    assert_eq!(
        find_row(&dead["results"], "name", "usedFn")["referenced"],
        true
    );
    assert_eq!(
        find_row(&dead["results"], "name", "deadConst")["referenced"],
        false
    );

    let ws_root = fixture_dir("ts-workspace-reexport-exports-of");
    let exp = call_json(
        exports_of_json_impl,
        json!({ "file": "packages/app/src/barrel.ts", "root": ws_root }),
    );
    assert_eq!(
        find_row(&exp["exports"], "name", "libMain")["resolved"],
        "packages/lib/src/index.ts"
    );
    assert_eq!(
        find_row(&exp["exports"], "name", "libSub")["resolved"],
        "packages/lib/src/sub.ts"
    );
    assert_eq!(
        find_row(&exp["exports"], "name", "localHelper")["resolved"],
        "packages/app/src/helper.ts"
    );
    assert_eq!(
        find_row(&exp["exports"], "name", "LibType")["resolved"],
        "packages/lib/src/types.ts"
    );
    assert!(find_row(&exp["exports"], "name", "x")
        .get("resolved")
        .is_none());
    assert!(find_row(&exp["exports"], "name", "y")
        .get("resolved")
        .is_none());
}
