use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_and_playwright, CheckFactPlan,
};
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, GraphFiles};
use crate::codebase::dependencies::TsConfig;

pub fn queue_graph(root: std::path::PathBuf) -> (DepGraph, CheckFactMap) {
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: vec![],
        paths_dir: root.clone(),
        base_url: None,
    };
    let plan = GraphBuildPlan {
        calls: true,
        imports: true,
        builtin_receivers: true,
        scoped_transaction_handles: true,
        ..Default::default()
    };
    let graph_files = GraphFiles::discover(&root);
    let files = graph_files.all().to_vec();
    let facts = collect_check_facts_with_graph_files_and_playwright(
        &root,
        files.clone(),
        files,
        CheckFactPlan {
            graph: plan.ts_fact_plan(),
            ..Default::default()
        },
        None,
    );
    let graph = DepGraph::build_with_plan_files_config_and_facts(
        &root,
        &tsconfig,
        plan,
        &graph_files,
        None,
        Some(&facts),
    )
    .unwrap();
    (graph, facts)
}
