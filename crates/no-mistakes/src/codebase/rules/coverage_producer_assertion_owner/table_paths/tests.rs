use super::*;
use crate::codebase::dependencies::graph::{GraphBuildPlan, GraphFiles};
use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::codebase::ts_source::facts::collect_ts_facts;

#[test]
fn dead_table_fanout_indexes_the_caller_once() {
    let root = normalize_path(&crate::test_support::rule_fixture_root(
        "coverage-producer-assertion-owner-forwarded",
    ));
    let files = GraphFiles::discover(&root);
    let plan = GraphBuildPlan {
        calls: true,
        imports: true,
        assertion_owners: true,
        ..GraphBuildPlan::default()
    };
    let facts = collect_ts_facts(files.indexable(), plan.ts_fact_plan());
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: vec![],
        paths_dir: root.clone(),
        base_url: None,
    };
    let graph = DepGraph::build_with_plan_files_config_and_facts(
        &root,
        &tsconfig,
        plan,
        &files,
        None,
        Some(&facts),
    )
    .unwrap();
    let sites: Vec<_> = graph
        .resolved_call_sites()
        .iter()
        .filter(|site| site.caller.as_deref() == Some("deadOnly"))
        .collect();
    let caller = source(sites[0]);
    let table_roots: Vec<_> = sites
        .iter()
        .flat_map(|site| site.target_nodes())
        .cloned()
        .collect();
    assert_eq!(table_roots.len(), 2);
    let by_caller: FxHashMap<_, _> = [(caller.clone(), sites)].into_iter().collect();
    let calls = builtins::CallIndex::new(&by_caller, &facts);
    let mut projections = 0;
    let paths = executable_dependents(&graph, &facts, table_roots, |node| {
        let Some(sites) = by_caller.get(node) else {
            return FxHashSet::default();
        };
        projections += 1;
        executable_targets(&facts, sites, &calls)
    })
    .unwrap();
    assert!(!paths.contains(&caller));
    assert_eq!(projections, 1);
}
