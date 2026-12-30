// no-mistakes-disable-file test-correspondence: covers components/script.rs, angular.rs, shared_traversal_computed.rs, shared_traversal_graph.rs, and lazy_imports.rs
use std::path::PathBuf;

fn fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases")
            .join(name),
    )
}

#[test]
fn valid_vue_svelte_astro_scripts_pass_check_without_parse_errors() {
    let root = fixture_root("component-valid-check");
    let check =
        crate::codebase::rules::run::run_check(&root, Some(&root.join(".no-mistakes.yml")), None)
            .expect("check on component-valid-check");
    assert!(
        check
            .iter()
            .all(|f| !f.message.contains("could not be analyzed")),
        "unexpected parse failure finding: {check:?}"
    );
    let graph = crate::codebase::dependencies::graph::DepGraph::build_with_plan(
        &root,
        &crate::codebase::ts_resolver::TsConfig::default(),
        crate::codebase::dependencies::graph::GraphBuildPlan::all(),
    )
    .expect("build DepGraph for component-valid-check");
    assert!(
        graph.script_parse_errors().is_empty(),
        "unexpected script parse errors: {:?}",
        graph.script_parse_errors()
    );
    assert!(
        graph.component_resource_gaps().is_empty(),
        "unexpected component gaps: {:?}",
        graph.component_resource_gaps()
    );
}

#[test]
fn angular_missing_target_and_computed_key_record_component_gaps() {
    let root = fixture_root("component-angular-variants");
    let graph = crate::codebase::dependencies::graph::DepGraph::build_with_plan(
        &root,
        &crate::codebase::ts_resolver::TsConfig::default(),
        crate::codebase::dependencies::graph::GraphBuildPlan::all(),
    )
    .expect("build DepGraph for component-angular-variants");
    let gaps = graph.component_resource_gaps();
    for file in ["unresolved.ts", "missing-target.ts", "computed-key.ts"] {
        assert!(
            graph.parse_error(&root.join(file)).is_none(),
            "{file} must not populate parse_errors"
        );
        assert!(
            gaps.iter().any(|(p, _)| p.ends_with(file)),
            "{file} missing from component_resource_gaps: {gaps:?}"
        );
    }
}

#[test]
fn reverse_queries_report_component_gaps_and_forward_component_imports() {
    use crate::codebase::dependencies::{
        collect_and_filter_entries, result_json, Direction, RelationshipArg, TraverseArgs,
    };
    use crate::codebase::queries::dead_exports::{run_json, DeadExportsArgs};
    use crate::codebase::timing::PhaseTimings;

    let gaps_root = fixture_root("component-gaps");
    let json = run_json(DeadExportsArgs {
        file: PathBuf::from("sample.ts"),
        names: vec![],
        root: Some(gaps_root.clone()),
        json: true,
        format: None,
        tsconfig: None,
    })
    .expect("dead-exports on component-gaps");
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    let files = report["incompleteFiles"].as_array().unwrap();
    assert!(
        files
            .iter()
            .all(|entry| entry["reason"] == "component-resource-gap"),
        "expected component-resource-gap reason: {files:?}"
    );

    let deps_args = TraverseArgs {
        files: vec![PathBuf::from("sample.ts")],
        root: Some(gaps_root.clone()),
        relationships: vec![RelationshipArg::Import],
        ..Default::default()
    };
    let deps_result = collect_and_filter_entries(
        &deps_args,
        Direction::Dependents,
        &gaps_root,
        &mut PhaseTimings::start(),
    )
    .expect("dependents on component-gaps");
    let deps_json: serde_json::Value =
        serde_json::from_str(&result_json(&deps_args, &deps_result).unwrap()).unwrap();
    let diagnostics = deps_json["diagnostics"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    assert!(
        diagnostics.iter().any(|d| {
            d["file"]
                .as_str()
                .is_some_and(|p| p.ends_with("Sketch.vue"))
        }),
        "expected Sketch.vue gap in dependents diagnostics: {deps_json}"
    );

    let imports_root = fixture_root("component-imports");
    let fwd_args = TraverseArgs {
        files: vec![PathBuf::from("Swatch.vue")],
        root: Some(imports_root.clone()),
        relationships: vec![RelationshipArg::Import],
        ..Default::default()
    };
    let fwd = collect_and_filter_entries(
        &fwd_args,
        Direction::Deps,
        &imports_root,
        &mut PhaseTimings::start(),
    )
    .expect("dependencies Swatch.vue --relationship import");
    assert!(
        fwd.file_paths().any(|p| p.ends_with("pigment.ts")),
        "expected pigment.ts in Swatch.vue forward imports"
    );
}

#[test]
fn symbol_dependents_reach_aliased_component_imports() {
    use crate::codebase::dependencies::{
        collect_and_filter_entries, Direction, RelationshipArg, TraverseArgs,
    };
    use crate::codebase::timing::PhaseTimings;

    let root = fixture_root("component-alias-and-routes");
    let args = TraverseArgs {
        files: vec![PathBuf::from("src/pigment.ts")],
        file_symbols: vec![Some("tint".into())],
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
    .expect("dependents src/pigment.ts#tint");
    assert!(
        result.file_paths().any(|p| p.ends_with("Panel.vue")),
        "expected Panel.vue in src/pigment.ts#tint dependents"
    );
}
