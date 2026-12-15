use crate::codebase::rules::coverage_producer_assertion_owner::source;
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
    let scope = producer_scope(&graph, std::slice::from_ref(&caller), &[]).unwrap();
    let mut scans = Vec::new();
    let incoming = |target: &NodeId| {
        scans.push(target.clone());
        graph.dependents_of_node(target)
    };
    let duplicates = vec![table_roots[0].clone(), table_roots[1].clone(), table_roots[0].clone()];
    let paths = executable_dependents(incoming, &facts, duplicates, &scope, (&graph, &by_caller), &Options::default(), |node| {
        let Some(sites) = by_caller.get(node) else {
            return FxHashSet::default();
        };
        projections += 1;
        executable_targets(&facts, sites, &calls, &Options::default())
    })
    .unwrap();
    assert!(!paths.contains(&caller));
    assert_eq!(projections, 1);
    assert_eq!(scans, table_roots.into_iter().rev().collect::<Vec<_>>());
}


#[test]
fn reverse_walk_skips_callers_outside_selected_producer_scope() {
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
    let owner = |name| {
        graph
            .resolved_call_sites()
            .iter()
            .find(|site| site.caller.as_deref() == Some(name))
            .map(source)
            .unwrap()
    };
    let dispatch = owner("scopedDispatch");
    let middle = owner("scopedMiddle");
    let producer = owner("scopedProducer");
    let disconnected_middle = owner("disconnectedMiddle");
    let scope = producer_scope(&graph, std::slice::from_ref(&producer), &[]).unwrap();
    assert!(scope.contains(&middle));
    assert!(!scope.contains(&disconnected_middle));

    let mut by_caller: FxHashMap<NodeId, Vec<&ResolvedCallSite>> = FxHashMap::default();
    for site in graph.resolved_call_sites() {
        by_caller.entry(source(site)).or_default().push(site);
    }
    let calls = builtins::CallIndex::new(&by_caller, &facts);
    let mut projected = FxHashSet::default();
    let incoming = |target: &NodeId| graph.dependents_of_node(target);
    executable_dependents(incoming, &facts, vec![dispatch], &scope, (&graph, &by_caller), &Options::default(), |node| {
        projected.insert(node.clone());
        let Some(sites) = by_caller.get(node) else {
            return FxHashSet::default();
        };
        executable_targets(&facts, sites, &calls, &Options::default())
    })
    .unwrap();
    assert!(projected.contains(&middle));
    assert!(projected.contains(&producer));
    assert!(!projected.contains(&disconnected_middle));
}
