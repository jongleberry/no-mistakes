use super::{dead_exports_json_impl, exports_of_json_impl};
use serde_json::json;
use std::path::PathBuf;

fn fixture_root(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis")
        .join(name)
        .join("fixture")
}

#[test]
fn component_importers_count_script_bindings_by_export_name() {
    let options = json!({
        "file": "src/routes/count.svelte.ts",
        "root": fixture_root("component-importers"),
    });
    let output =
        dead_exports_json_impl(crate::options::test_json_arg(options.to_string())).unwrap();
    let report: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(report["partial"], false);
    assert_eq!(report["anyDead"], true);
    for (name, count) in [
        ("counter", 1),
        ("panel", 1),
        ("label", 2),
        ("default", 2),
        ("unused", 0),
    ] {
        let row = report["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["name"] == name)
            .unwrap();
        assert_eq!(row["importerCount"], count, "{row}");
        assert_eq!(row["referenced"], count > 0);
    }
    let options = json!({
        "file": "src/routes/helpers.ts",
        "root": fixture_root("component-importers"),
    });
    let output = exports_of_json_impl(crate::options::test_json_arg(options.to_string())).unwrap();
    let report: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(
        report["exports"][0]["importers"],
        json!(["src/routes/+page.svelte", "src/routes/Panel.vue"])
    );
}

#[test]
fn component_importers_preserve_uncertainty_for_broken_scripts() {
    let options = json!({"file":"value.ts","root":fixture_root("component-importers-gap")});
    let output =
        dead_exports_json_impl(crate::options::test_json_arg(options.to_string())).unwrap();
    let report: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(report["partial"], true);
    assert_eq!(report["incompleteFiles"][0]["file"], "Broken.vue");
    assert_eq!(report["results"][0]["uncertain"], true);
    assert_eq!(report["anyDead"], false);
}

#[test]
fn component_importers_contribute_script_calls_to_signature_impact() {
    let options = json!({
        "root": fixture_root("component-importers"),
        "files": ["src/routes/helpers.ts"],
        "mode": "signature-impact",
        "symbol": "format",
    });
    let output =
        crate::codebase::symbols_json_impl(crate::options::test_json_arg(options.to_string()))
            .unwrap();
    let report: serde_json::Value = serde_json::from_str(&output).unwrap();
    let callers = report["productionCallers"].as_array().unwrap();
    for file in ["src/routes/+page.svelte", "src/routes/Panel.vue"] {
        assert!(
            callers.iter().any(|caller| caller["file"] == file),
            "{report}"
        );
    }
}

#[test]
fn append_contract_cli_and_node_keep_unread_appends() {
    use clap::Parser;
    use no_mistakes::codebase::queries::{sql_relations, SqlRelationsArgs};
    use serde_json::Value;
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sql-relations/identifier");
    let mut args = SqlRelationsArgs::try_parse_from([
        "sql-relations",
        "--sql-tag",
        "sql-template-strings#default",
        "--import-specifier",
        "db",
        "--sql-identifier-helper",
        "./helpers.mts#assertWhitelistedSqlIdentifier:0",
        "demo.mts",
    ])
    .unwrap();
    args.root = Some(root);
    let report: Value = serde_json::from_str(&sql_relations::run_json(args).unwrap()).unwrap();
    assert_eq!(report["dynamicRelations"].as_array().unwrap().len(), 2);
    assert_eq!(report["unresolved"].as_array().unwrap().len(), 3);
    assert!(SqlRelationsArgs::try_parse_from([
        "sql-relations",
        "--sql-identifier-helper",
        "bad",
        "demo.mts"
    ])
    .is_err());
}

#[test]
fn dead_exports_napi_and_analyze_project_keep_unreadable_remix_and_flat_routes_uncertain() {
    let root = fixture_root("queries-react-router");
    for file in [
        "remix-vite-callback/web/routes/login.tsx",
        "remix-vite-ident/web/routes/login.tsx",
        "remix-vite-conditional/web/routes/login.tsx",
        "remix-vite-wrapped/web/routes/login.tsx",
        "flat-ignored-dynamic/app/routes/login.tsx",
        "flat-root-dynamic/app/routes/login.tsx",
    ] {
        let direct_json = dead_exports_json_impl(crate::options::test_json_arg(
            json!({ "file": file, "root": root }).to_string(),
        ))
        .unwrap();
        let direct: serde_json::Value = serde_json::from_str(&direct_json).unwrap();
        let loader = direct["results"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["name"] == "loader")
            .unwrap();
        assert_eq!(loader["reason"], "react-router-unknown", "{file}: {direct}");
        assert_eq!(loader["uncertain"], true, "{file}: {direct}");
        assert_eq!(direct["anyDead"], true, "{file}: {direct}");

        let batched_json =
            crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
                json!({
                    "root": root,
                    "reports": [{ "type": "deadExports", "file": file }]
                })
                .to_string(),
            ))
            .unwrap();
        let batched: serde_json::Value = serde_json::from_str(&batched_json).unwrap();
        assert_eq!(batched["reports"][0]["result"], direct, "{file}");
    }
}
