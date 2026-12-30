// no-mistakes-disable-file test-correspondence: covers call_sites/prepared.rs, reverse/build.rs, fact_lookup_fallback.rs, and forbidden-dependencies through components
use std::path::PathBuf;

fn fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases")
            .join(name),
    )
}

fn incomplete_files(json: &str) -> Vec<(String, String)> {
    let report: serde_json::Value = serde_json::from_str(json).expect("valid JSON");
    assert_eq!(report["partial"], true, "{json}");
    let mut rows: Vec<_> = report["incompleteFiles"]
        .as_array()
        .expect("incompleteFiles array")
        .iter()
        .map(|item| {
            (
                item["file"].as_str().unwrap_or_default().to_owned(),
                item["reason"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect();
    rows.sort();
    rows
}

#[test]
fn every_reverse_command_reports_same_component_gaps() {
    use crate::codebase::dependencies::{
        collect_and_filter_entries, result_json, Direction, RelationshipArg, TraverseArgs,
    };
    use crate::codebase::queries::{
        call_sites::{run_json as call_sites_json, CallSitesArgs},
        dead_exports::{run_json as dead_exports_json, DeadExportsArgs},
        exports_of::{run_json as exports_of_json, ExportsOfArgs},
        importers::{run_json as importers_json, ImportersArgs},
    };
    use crate::codebase::timing::PhaseTimings;

    let root = fixture_root("component-gaps");
    let expected = vec![
        ("Sketch.vue".into(), "component-resource-gap".into()),
        ("entry.ts".into(), "component-resource-gap".into()),
    ];

    let importers = importers_json(ImportersArgs {
        file: PathBuf::from("sample.ts"),
        tests: false,
        root: Some(root.clone()),
        tsconfig: None,
        format: None,
        json: true,
    })
    .unwrap();
    assert_eq!(incomplete_files(&importers), expected, "importers");

    let dead = dead_exports_json(DeadExportsArgs {
        file: PathBuf::from("sample.ts"),
        names: vec![],
        root: Some(root.clone()),
        json: true,
        format: None,
        tsconfig: None,
    })
    .unwrap();
    assert_eq!(incomplete_files(&dead), expected, "dead-exports");

    let exports = exports_of_json(ExportsOfArgs {
        file: PathBuf::from("sample.ts"),
        no_importers: false,
        root: Some(root.clone()),
        json: true,
        format: None,
        tsconfig: None,
    })
    .unwrap();
    assert_eq!(incomplete_files(&exports), expected, "exports-of");

    let calls = call_sites_json(CallSitesArgs {
        file: PathBuf::from("sample.ts"),
        export_name: "sample".into(),
        root: Some(root.clone()),
        json: true,
        format: None,
        tsconfig: None,
    })
    .unwrap();
    assert_eq!(incomplete_files(&calls), expected, "call-sites");

    // `dependents` and `related` share `Direction::Dependents`.
    let args = TraverseArgs {
        files: vec![PathBuf::from("sample.ts")],
        root: Some(root.clone()),
        relationships: vec![RelationshipArg::Import],
        ..Default::default()
    };
    let result = collect_and_filter_entries(
        &args,
        Direction::Dependents,
        &root,
        &mut PhaseTimings::start(),
    )
    .unwrap();
    let json: serde_json::Value =
        serde_json::from_str(&result_json(&args, &result).unwrap()).unwrap();
    let mut diag_files: Vec<_> = json["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|d| d["file"].as_str().map(str::to_owned))
        .collect();
    diag_files.sort();
    assert_eq!(diag_files, vec!["Sketch.vue", "entry.ts"], "{json}");

    // `call-sites` also reports missing Angular resource targets.
    let ng_root = fixture_root("component-angular-variants");
    let ng_calls = call_sites_json(CallSitesArgs {
        file: PathBuf::from("card.ts"),
        export_name: "Card".into(),
        root: Some(ng_root),
        json: true,
        format: None,
        tsconfig: None,
    })
    .unwrap();
    let ng_incomplete = incomplete_files(&ng_calls);
    assert!(
        ng_incomplete
            .iter()
            .any(|(f, r)| f == "missing-target.ts" && r == "component-resource-gap"),
        "expected missing-target.ts in {ng_incomplete:?}"
    );
}

#[test]
fn forbidden_dependencies_reaches_target_behind_component() {
    use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphBuildPlan, NodeId};
    use crate::codebase::ts_resolver::TsConfig;
    let root = fixture_root("component-forbidden-dep");
    let allowed: std::collections::HashSet<_> = [
        EdgeKind::Import,
        EdgeKind::TypeImport,
        EdgeKind::DynamicImport,
        EdgeKind::AssetImport,
    ]
    .into_iter()
    .collect();
    let plan = GraphBuildPlan::from_allowed(Some(&allowed));
    let graph = DepGraph::build_with_plan(&root, &TsConfig::default(), plan)
        .expect("build DepGraph for component-forbidden-dep");
    let entry = NodeId::file(root.join("src/entry.ts"));
    let panel = NodeId::file(root.join("src/Panel.vue"));
    let secret = NodeId::file(root.join("src/secret.ts"));
    let deps = graph.deps_of(&[entry], None, Some(&allowed));
    assert!(
        deps.iter().any(|e| e.node == panel) && deps.iter().any(|e| e.node == secret),
        "expected entry.ts -> Panel.vue -> secret.ts in {deps:?}"
    );
}

#[test]
fn missing_local_scripts_follow_query_visibility() {
    use crate::codebase::dependencies::{
        collect_and_filter_entries, result_json, Direction, TraverseArgs,
    };
    use crate::codebase::queries::dead_exports::{run_json, DeadExportsArgs};
    use crate::codebase::timing::PhaseTimings;

    let root = fixture_root("component-missing-local");
    let owners = ["Panel.astro", "Panel.svelte", "Panel.vue"];
    let dead = run_json(DeadExportsArgs {
        file: "lib.ts".into(),
        names: vec![],
        root: Some(root.clone()),
        json: true,
        format: None,
        tsconfig: None,
    })
    .unwrap();
    assert_eq!(
        incomplete_files(&dead),
        owners.map(|name| (name.to_owned(), "component-resource-gap".into()))
    );

    for (direction, file) in [
        (Direction::Deps, "entry.ts"),
        (Direction::Dependents, "lib.ts"),
    ] {
        let args = TraverseArgs {
            files: vec![file.into()],
            root: Some(root.clone()),
            ..Default::default()
        };
        let result =
            collect_and_filter_entries(&args, direction, &root, &mut PhaseTimings::start())
                .unwrap();
        let report: serde_json::Value =
            serde_json::from_str(&result_json(&args, &result).unwrap()).unwrap();
        let gaps: Vec<_> = report["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|gap| gap["file"].as_str().unwrap())
            .collect();
        assert_eq!(gaps, owners);
    }
}
