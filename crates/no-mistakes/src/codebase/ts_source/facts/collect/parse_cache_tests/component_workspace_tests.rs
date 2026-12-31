// no-mistakes-disable-file test-correspondence: covers components.rs, builder_core/body.rs, reverse/build.rs, call_sites.rs, builder_edges_symbols.rs, and edge_symbol_import_selectors.rs
use std::path::PathBuf;

fn fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases")
            .join(name),
    )
}

#[test]
fn workspace_component_imports_expand_without_external_gaps() {
    use crate::codebase::queries::dead_exports::{run_json, DeadExportsArgs};
    let root = fixture_root("component-workspace-imports");
    let json = run_json(DeadExportsArgs {
        file: PathBuf::from("packages/ui/src/helper.ts"),
        names: vec![],
        root: Some(root),
        json: true,
        format: None,
        tsconfig: None,
    })
    .expect("dead-exports on component-workspace-imports");
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(report["partial"], false, "{report}");
    assert_eq!(report["incompleteFiles"], serde_json::json!([]));
    assert_eq!(report["results"][0]["name"], "helper");
    assert_eq!(report["results"][0]["importerCount"], 1);
    assert_eq!(report["results"][1]["name"], "unused");
    assert_eq!(report["results"][1]["importerCount"], 0);
}

#[test]
fn unresolved_workspace_component_records_gap_without_external_noise() {
    use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
    use crate::codebase::queries::dead_exports::{run_json, DeadExportsArgs};
    use crate::codebase::ts_resolver::TsConfig;
    let root = fixture_root("component-workspace-gap");
    let json = run_json(DeadExportsArgs {
        file: PathBuf::from("packages/ui/src/helper.ts"),
        names: vec![],
        root: Some(root.clone()),
        json: true,
        format: None,
        tsconfig: None,
    })
    .expect("dead-exports on component-workspace-gap");
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(report["partial"], true, "{report}");
    let incomplete = report["incompleteFiles"].as_array().unwrap();
    assert_eq!(incomplete.len(), 1, "{incomplete:?}");
    assert_eq!(incomplete[0]["file"], "apps/web/src/page.ts");
    assert_eq!(incomplete[0]["reason"], "component-resource-gap");
    assert!(
        incomplete[0]["message"]
            .as_str()
            .unwrap()
            .contains("@acme/ui/Missing.vue"),
        "{incomplete:?}"
    );

    let graph = DepGraph::build_with_plan(&root, &TsConfig::default(), GraphBuildPlan::all())
        .expect("build DepGraph for component-workspace-gap");
    let gaps = graph.component_resource_gaps();
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert!(gaps[0].0.ends_with("apps/web/src/page.ts"), "{gaps:?}");
    assert!(gaps[0].1.contains("@acme/ui/Missing.vue"), "{gaps:?}");
}

#[test]
fn call_sites_finds_calls_inside_component_scripts_and_reports_gaps() {
    use crate::codebase::queries::call_sites::{run_json, CallSitesArgs};
    let root = fixture_root("component-call-sites");
    let json = run_json(CallSitesArgs {
        file: PathBuf::from("format.ts"),
        export_name: "formatLabel".into(),
        root: Some(root),
        tsconfig: None,
        format: None,
        json: true,
    })
    .expect("call-sites on component-call-sites");
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(report["partial"], false, "{report}");
    let sites = report["callSites"].as_array().unwrap();
    assert_eq!(sites.len(), 1, "{report}");
    assert_eq!(sites[0]["file"], "Card.vue");
    assert_eq!(sites[0]["line"], 3);
    assert_eq!(sites[0]["argCount"], 1);
    assert_eq!(sites[0]["args"], serde_json::json!(["string"]));

    let gaps_json = run_json(CallSitesArgs {
        file: PathBuf::from("sample.ts"),
        export_name: "sample".into(),
        root: Some(fixture_root("component-gaps")),
        tsconfig: None,
        format: None,
        json: true,
    })
    .expect("call-sites on component-gaps");
    let gaps_report: serde_json::Value = serde_json::from_str(&gaps_json).unwrap();
    assert_eq!(gaps_report["partial"], true, "{gaps_report}");
    assert!(
        gaps_report["incompleteFiles"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["file"] == "Sketch.vue"
                && entry["reason"] == "component-resource-gap"),
        "expected Sketch.vue component-resource-gap in {gaps_report}"
    );
}

#[test]
fn symbol_edges_include_component_script_imports() {
    use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphBuildPlan, NodeId};
    use crate::codebase::ts_resolver::TsConfig;
    let call_root = fixture_root("component-call-sites");
    let call_graph = DepGraph::build_with_plan(
        &call_root,
        &TsConfig::default(),
        GraphBuildPlan {
            symbols: true,
            ..GraphBuildPlan::imports_and_workspace()
        },
    )
    .expect("build DepGraph with symbols for component-call-sites");
    let card = NodeId::file(call_root.join("Card.vue"));
    let format_label = NodeId::symbol(call_root.join("format.ts"), "formatLabel");
    let call_deps: Vec<_> = call_graph
        .dependencies_of_node(&card)
        .into_iter()
        .flatten()
        .collect();
    assert!(
        call_deps
            .iter()
            .any(|(to, kind)| **to == format_label && **kind == EdgeKind::Import),
        "expected Import edge from Card.vue to format.ts#formatLabel, got {call_deps:?}"
    );

    let root = fixture_root("component-imports");
    let graph = DepGraph::build_with_plan(
        &root,
        &TsConfig::default(),
        GraphBuildPlan {
            symbols: true,
            symbol_import_selectors: true,
            ..GraphBuildPlan::imports_and_workspace()
        },
    )
    .expect("build DepGraph with symbol_import_selectors for component-imports");
    let swatch = NodeId::file(root.join("Swatch.vue"));
    let tint = NodeId::symbol(root.join("pigment.ts"), "tint");
    let swatch_deps: Vec<_> = graph
        .dependencies_of_node(&swatch)
        .into_iter()
        .flatten()
        .collect();
    assert!(
        swatch_deps
            .iter()
            .any(|(to, kind)| **to == tint && **kind == EdgeKind::SymbolImport),
        "expected SymbolImport edge from Swatch.vue to pigment.ts#tint, got {swatch_deps:?}"
    );
}

#[test]
fn workspace_require_component_uses_require_export_condition() {
    use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphBuildPlan, NodeId};
    use crate::codebase::ts_resolver::TsConfig;
    let root = fixture_root("component-workspace-require");
    let graph = DepGraph::build_with_plan(
        &root,
        &TsConfig::default(),
        GraphBuildPlan::imports_and_workspace(),
    )
    .expect("build workspace graph");
    let page = NodeId::file(root.join("apps/web/src/page.cjs"));
    let dependencies: Vec<_> = graph
        .dependencies_of_node(&page)
        .into_iter()
        .flatten()
        .collect();
    assert_eq!(
        dependencies,
        [(
            &NodeId::file(root.join("packages/ui/src/CjsCard.vue")),
            &EdgeKind::WorkspaceImport
        )]
    );
}

// Both cards import their own helper regardless of which one page.cjs loads.
#[test]
fn workspace_require_component_counts_both_script_readers() {
    use crate::codebase::queries::dead_exports::{run_json, DeadExportsArgs};
    let root = fixture_root("component-workspace-require");
    let run = |file: &str| -> serde_json::Value {
        let json = run_json(DeadExportsArgs {
            file: PathBuf::from(file),
            names: vec![],
            root: Some(root.clone()),
            json: true,
            format: None,
            tsconfig: None,
        })
        .unwrap_or_else(|err| panic!("dead-exports on {file}: {err}"));
        serde_json::from_str(&json).unwrap()
    };
    let cjs = run("packages/ui/src/cjs-helper.ts");
    assert_eq!(cjs["partial"], false, "{cjs}");
    assert_eq!(cjs["results"][0]["importerCount"], 1, "{cjs}");
    let esm = run("packages/ui/src/esm-helper.ts");
    assert_eq!(esm["partial"], false, "{esm}");
    assert_eq!(esm["results"][0]["importerCount"], 1, "{esm}");
}
