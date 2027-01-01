// no-mistakes-disable-file test-correspondence: covers angular.rs, components.rs, builder_core/body.rs, and tests/impact.rs
use std::path::PathBuf;

#[test]
fn angular_bare_style_url_and_check_graph_rule() {
    use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphBuildPlan, NodeId};
    use crate::codebase::ts_resolver::TsConfig;
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/component-angular-variants"),
    );
    let graph = DepGraph::build_with_plan(&root, &TsConfig::default(), GraphBuildPlan::all())
        .expect("build DepGraph for component-angular-variants");
    let card = NodeId::file(root.join("card.ts"));
    for asset in ["card.html", "card.css"] {
        let target = NodeId::file(root.join(asset));
        assert!(
            graph
                .dependencies_of_node(&card)
                .into_iter()
                .flatten()
                .any(|(to, kind)| to == &target && *kind == EdgeKind::AssetImport),
            "missing asset edge for {asset}"
        );
    }
    assert!(graph.parse_error(&root.join("unresolved.ts")).is_none());
    assert!(graph
        .component_resource_gaps()
        .iter()
        .any(|(p, _)| p.ends_with("unresolved.ts")));
    let check =
        crate::codebase::rules::run::run_check(&root, Some(&root.join(".no-mistakes.yml")), None)
            .expect("check on component-angular-variants");
    assert!(
        check
            .iter()
            .all(|f| !f.message.contains("could not be analyzed")),
        "unexpected parse failure finding: {check:?}"
    );
}

#[test]
fn tsconfig_alias_and_component_gap_plan_warnings() {
    use crate::codebase::queries::dead_exports::{run_json, DeadExportsArgs};
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/component-alias-and-routes"),
    );
    let json = run_json(DeadExportsArgs {
        file: PathBuf::from("src/pigment.ts"),
        names: vec![],
        root: Some(root.clone()),
        json: true,
        format: None,
        tsconfig: None,
    })
    .expect("dead-exports on component-alias-and-routes");
    let report: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(report["results"][0]["name"], "tint");
    assert_eq!(report["results"][0]["importerCount"], 1);
    assert_eq!(report["results"][1]["name"], "unused");
    assert_eq!(report["results"][1]["importerCount"], 0);

    // Check-fact graph path (check_facts + DepGraph::build_with_prepared_check_facts_and_session)
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    let files = vec![
        root.join("src/pigment.ts"),
        root.join("src/display.test.ts"),
    ];
    let all = vec![
        root.join("src/pigment.ts"),
        root.join("src/components/Panel.vue"),
        root.join("src/display.test.ts"),
        root.join("tsconfig.json"),
    ];
    let plan = crate::codebase::dependencies::graph::GraphBuildPlan {
        assets: true,
        ..crate::codebase::dependencies::graph::GraphBuildPlan::imports_and_workspace()
    };
    let tsconfig =
        crate::codebase::ts_resolver::load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let catalog = crate::codebase::ts_resolver::TsConfigCatalog::forced(
        &root,
        tsconfig.clone(),
        Some(root.join("tsconfig.json")),
    );
    let visible = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &all);
    let prepared = crate::codebase::dependencies::graph::prepare_graph_config(
        &root,
        plan,
        &Default::default(),
        &Default::default(),
        &visible,
    )
    .expect("prepare graph config");
    let (graph_plan, _) =
        crate::codebase::dependencies::graph::ts_fact_plan_and_context_for_plan_with_prepared(
            &root, plan, &prepared,
        );
    let check_facts =
        crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_session(
            &session,
            &root,
            files,
            all.clone(),
            crate::codebase::check_facts::CheckFactPlan {
                graph: graph_plan,
                ..Default::default()
            },
            None,
        );
    let check_graph =
        crate::codebase::dependencies::graph::DepGraph::build_with_prepared_check_facts_and_session(
            crate::codebase::dependencies::graph::PreparedCheckFactGraphBuildRequest {
                root: &root,
                tsconfig: &tsconfig,
                tsconfig_catalog: &catalog,
                plan,
                files: all,
                config_path: None,
                facts: &check_facts,
                playwright: None,
                prepared: &prepared,
            },
            session,
        )
        .expect("build DepGraph from check facts");
    let pigment = crate::codebase::dependencies::graph::NodeId::file(root.join("src/pigment.ts"));
    let display_test =
        crate::codebase::dependencies::graph::NodeId::file(root.join("src/display.test.ts"));
    let deps = check_graph.dependents_of(&[pigment], None, None);
    assert!(
        deps.iter().any(|entry| entry.node == display_test),
        "expected check-fact graph to reach src/display.test.ts via @/components/Panel.vue"
    );

    let gaps_root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/component-gaps"),
    );
    let gaps_graph = crate::codebase::dependencies::graph::DepGraph::build_with_plan(
        &gaps_root,
        &crate::codebase::ts_resolver::TsConfig::default(),
        crate::codebase::dependencies::graph::GraphBuildPlan::all(),
    )
    .expect("build DepGraph for component-gaps");
    let mut warned: Vec<String> = gaps_graph
        .script_parse_errors()
        .into_iter()
        .map(|(path, _)| path)
        .chain(
            gaps_graph
                .component_resource_gaps()
                .into_iter()
                .map(|(path, _)| path),
        )
        .map(|path| {
            no_mistakes_invocation::RepoPath::slash_os_display(
                path.strip_prefix(&gaps_root).unwrap_or(path),
            )
        })
        .collect();
    warned.sort_unstable();
    assert!(
        warned.iter().any(|file| file == "Sketch.vue")
            && warned.iter().any(|file| file == "entry.ts"),
        "{warned:?}"
    );
}
