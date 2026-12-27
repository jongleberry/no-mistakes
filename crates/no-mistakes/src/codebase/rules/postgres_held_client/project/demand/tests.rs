use super::super::project_graph;
use crate::codebase::check_facts::{collect_check_facts, CheckFactPlan};
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::codebase::ts_source::facts::TsFactPlan;
use std::path::Path;

#[test]
fn follows_helpers_and_unions_applications_without_projecting_disconnected_calls() {
    let root = normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/sql-projection-scope"),
    );
    let config =
        crate::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let files = [
        "service.ts",
        "shared.ts",
        "query.ts",
        "explain.ts",
        "web.ts",
        "barrel.ts",
    ]
    .map(|name| root.join(name))
    .to_vec();
    let facts = collect_check_facts(
        &root,
        files,
        CheckFactPlan {
            graph: TsFactPlan {
                imports: true,
                function_calls: true,
                module_bindings: true,
                value_flow: true,
                call_arguments: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    let graph = DepGraph::build_with_plan(
        &root,
        &TsConfig {
            dir: root.clone(),
            paths_dir: root.clone(),
            ..Default::default()
        },
        GraphBuildPlan {
            calls: true,
            imports: true,
            ..Default::default()
        },
    )
    .unwrap();
    let sources = crate::codebase::rules::source_store_for_files(facts.graph_file_universe());
    let scoped = config.scoped_for_rule_execution(super::super::super::RULE_ID, Some(vec![1]));
    let projected = project_graph(&root, &scoped, &sources, &graph, &facts);
    let file = |name: &str| {
        projected
            .project
            .file(projected.file_id(&root.join(name)).unwrap())
    };
    for name in ["service.ts", "shared.ts", "query.ts", "explain.ts"] {
        assert!(!file(name).call_sites.is_empty(), "{name}");
    }
    assert!(!graph.call_sites_in_file(&root.join("web.ts")).is_empty());
    assert!(file("web.ts").call_sites.is_empty());
    assert!(file("web.ts").module_callables.contains_key("render"));

    // An incomplete source store cannot rule out an inferred framework root.
    let mut inferred = config.clone();
    inferred.projects.insert(
        "app".into(),
        crate::config::v2::schema::Project {
            type_: Some(crate::config::v2::schema::ProjectType::Nextjs),
            ..Default::default()
        },
    );
    inferred.rules[0].projects.push("app".into());
    let fallback = project_graph(&root, &inferred, &sources, &graph, &facts);
    let web = fallback.file_id(&root.join("web.ts")).unwrap();
    assert!(!fallback.project.file(web).call_sites.is_empty());

    let mut broad = config.clone();
    broad.rules[0].include.clear();
    let complete = project_graph(&root, &broad, &sources, &graph, &facts);
    let web = complete.file_id(&root.join("web.ts")).unwrap();
    assert!(!complete.project.file(web).call_sites.is_empty());
}
