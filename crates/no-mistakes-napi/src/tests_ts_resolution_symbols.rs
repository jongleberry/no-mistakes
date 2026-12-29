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
    assert!(js_dep["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .any(|path| path == "src/app.js"));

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
    assert!(!PathBuf::from(&ws_root).join("tsconfig.json").exists());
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

#[test]
fn nested_base_url_aliases_agree_across_reverse_queries() {
    for (fixture, file, used) in [
        ("saffron-shadow", "lib/amber.ts", true),
        ("saffron-nested", "lib/amber.ts", true),
        ("saffron-exact", "lib/amber.ts", true),
        ("saffron-exact", "fallback/amber.ts", false),
        ("saffron-missing", "lib/amber.ts", false),
        ("saffron-inherited", "lib/amber.ts", false),
        ("saffron-rebased", "lib/amber.ts", false),
        ("saffron-rebased", "reef/src/lib/amber.ts", true),
        ("saffron-repeat", "lib/amber.ts", true),
    ] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/importers")
            .join(fixture);
        let input = json!({"root":root, "file":file});
        let callers = call_json(super::queries::importers_json_impl, input.clone());
        let exports = call_json(exports_of_json_impl, input.clone());
        let dead = call_json(dead_exports_json_impl, input);
        let graph = call_json(
            dependents_json_impl,
            json!({"root":root,"files":[file],"depth":1}),
        );
        let expected: Vec<_> = used
            .then_some("reef/src/deep/shell.ts")
            .into_iter()
            .collect();
        let readers = &callers["directImporters"];
        assert_eq!(readers, &json!(expected), "{fixture} {file}");
        assert_eq!(
            &exports["exports"][0]["importers"], readers,
            "{fixture} {file}"
        );
        assert_eq!(dead["anyDead"], !used, "{fixture} {file}");
        assert_eq!(dead["results"][0]["importerCount"], expected.len());
        let paths = graph["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["path"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(paths, expected, "{fixture} {file}");
    }
}
