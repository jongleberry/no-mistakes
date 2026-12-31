use super::*;

// Output cases moved to cli_rra_snapshot_unconstructed_error_class.

#[test]
fn aliases_captured_after_package_member_mutation_keep_constructor_identity() {
    let root = fixture()
        .parent()
        .unwrap()
        .join("post-mutation-aliases/fixture");
    let graph = no_mistakes_core::codebase::dependencies::graph::DepGraph::build_with_plan(
        &root,
        &no_mistakes_core::codebase::ts_resolver::TsConfig {
            dir: root.clone(),
            paths_dir: root.clone(),
            ..Default::default()
        },
        no_mistakes_core::codebase::dependencies::graph::GraphBuildPlan {
            calls: true,
            extends: true,
            ..Default::default()
        },
    )
    .unwrap();
    for callee in ["Snapshot", "pg.Pool"] {
        let site = graph
            .resolved_call_sites()
            .iter()
            .find(|site| site.file.ends_with("app/facade.ts") && site.source_callee.as_ref() == callee)
            .unwrap();
        assert_eq!(
            graph.constructor_class(&site.file, site.offset),
            None,
            "{callee}"
        );
    }
}
