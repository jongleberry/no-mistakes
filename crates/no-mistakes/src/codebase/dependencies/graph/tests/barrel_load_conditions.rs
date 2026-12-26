use super::*;

#[test]
fn barrel_consumers_select_only_their_own_load_condition() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/codebase/dependencies/barrel-load-conditions")
        .canonicalize()
        .unwrap();
    let mut plan = GraphBuildPlan::imports_and_workspace();
    plan.barrel_reexport_selectors = true;
    let graph = DepGraph::build_with_plan(&root, &TsConfig::default(), plan).unwrap();
    for (consumer, expected) in [
        ("consumer.cts", "classic.ts"),
        ("consumer.mts", "modern.ts"),
    ] {
        for barrel in ["classic.ts", "modern.ts"] {
            assert_eq!(
                has_edge(
                    &graph,
                    NodeId::file(root.join(consumer)),
                    NodeId::symbol(root.join(barrel), "draw"),
                    EdgeKind::SymbolImport,
                ),
                barrel == expected,
                "{consumer} -> {barrel}"
            );
        }
    }
}
