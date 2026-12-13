use super::*;
use crate::codebase::dependencies::graph::{GraphBuildPlan, GraphFiles};
use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::codebase::ts_source::facts::collect_ts_facts;

fn setup() -> (DepGraph, crate::codebase::ts_source::facts::TsFactMap) {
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
    (graph, facts)
}

fn run_producer(
    graph: &DepGraph,
    facts: &crate::codebase::ts_source::facts::TsFactMap,
    symbol: &str,
    max_depth: Option<usize>,
    max_nodes: Option<usize>,
) -> (traversal::Outcome, usize) {
    let options = Options {
        producers: vec![config::Function {
            file: "shared-helper-chain.mts".into(),
            symbol: symbol.into(),
        }],
        assertions: vec![config::Import {
            module: "node:assert/strict".into(),
            export: "equal".into(),
        }],
        ownership: Vec::new(),
        max_depth,
        max_nodes,
    };
    let mut table_roots = Vec::new();
    let mut sites: FxHashMap<NodeId, Vec<&ResolvedCallSite>> = FxHashMap::default();
    let replaced: FxHashSet<_> = graph
        .assertion_call_sites()
        .iter()
        .map(|s| {
            (
                &s.file,
                s.caller_id,
                s.offset,
                s.invocation,
                &s.source_callee,
            )
        })
        .collect();
    for site in graph
        .resolved_call_sites()
        .iter()
        .filter(|s| {
            !replaced.contains(&(
                &s.file,
                s.caller_id,
                s.offset,
                s.invocation,
                &s.source_callee,
            ))
        })
        .chain(graph.assertion_call_sites())
    {
        let caller = source(site);
        if graph
            .forwarded_assertion_sites(site)
            .iter()
            .any(|s| s.table_members.as_ref().is_some_and(|m| !m.is_empty()))
        {
            table_roots.push(caller.clone());
        }
        sites.entry(caller).or_default().push(site);
    }
    let calls = builtins::CallIndex::new(&sites, facts);
    let node = sites
        .keys()
        .find(|node| {
            matches!(
                node,
                NodeId::Symbol { file, symbol: name, .. }
                    if file.ends_with("shared-helper-chain.mts") && name.as_ref() == symbol
            )
        })
        .cloned()
        .unwrap_or_else(|| panic!("missing producer node {symbol}"));
    let scope = table_paths::producer_scope(graph, std::slice::from_ref(&node), &[]).unwrap();
    let paths = table_paths::executable_dependents(
        |target| graph.dependents_of_node(target),
        facts,
        table_roots,
        &scope,
        (graph, &sites),
        &options,
        |caller| {
            let occ = sites.get(caller).map_or(&[][..], Vec::as_slice);
            table_paths::executable_targets(facts, occ, &calls, &options)
        },
    )
    .unwrap();
    let mut visits = 0;
    let outcome = traversal::analyze_counted(
        &node,
        &options,
        graph,
        facts,
        (&sites, &calls),
        (&[], &paths),
        Some(&mut visits),
    );
    (outcome, visits)
}

#[test]
fn runner_members_reuse_shared_helper_chain_traversal() {
    let (graph, facts) = setup();

    // 32 members -> 60-helper chain: without memoization this visits ~1,954 nodes.
    let (out, visits) = run_producer(&graph, &facts, "sharedChainProducer", None, None);
    assert!(out.assertion && out.missing_members.is_empty() && !out.uncertain());
    assert!(
        visits < 120,
        "expected shared 60-helper chain reuse, visited {visits} nodes"
    );

    // Depth-limited shared chain reuses exact-depth summaries across all 32 members.
    let (out, visits) = run_producer(&graph, &facts, "sharedChainDepthLimited", Some(20), None);
    assert!(out.uncertain());
    assert!(
        visits < 80,
        "expected depth-limited chain reuse, visited {visits} nodes"
    );

    // Node-limited shared chain reuses frozen-budget summaries across all 32 members.
    let (out, visits) = run_producer(&graph, &facts, "sharedChainNodeLimited", None, Some(40));
    assert!(out.uncertain());
    assert!(
        visits < 60,
        "expected node-limited chain reuse, visited {visits} nodes"
    );
}

#[test]
fn traversal_memo_preserves_depth_bindings_cycles_and_nested_tables() {
    let (graph, facts) = setup();

    let (depth_out, _) = run_producer(&graph, &facts, "shallowAndDeepDepthProducer", Some(5), None);
    assert!(
        depth_out.uncertain(),
        "deeper member must not reuse shallow member's depth proof"
    );

    let (bound_out, _) = run_producer(&graph, &facts, "distinctBoundCallbacksProducer", None, None);
    assert_eq!(bound_out.missing_members.len(), 1);
    assert!(!bound_out.uncertain());

    let (cyc_ok, _) = run_producer(&graph, &facts, "cyclicOwnedSharedProducer", None, None);
    assert!(cyc_ok.assertion && cyc_ok.missing_members.is_empty() && !cyc_ok.uncertain());

    let (cyc_miss, _) = run_producer(&graph, &facts, "cyclicUnownedSharedProducer", None, None);
    assert_eq!(cyc_miss.missing_members.len(), 2);

    let (nested, _) = run_producer(&graph, &facts, "nestedTableChainProducer", None, None);
    assert!(nested.assertion && nested.missing_members.is_empty() && !nested.uncertain());

    let (cyc_nested, _) = run_producer(&graph, &facts, "cyclicNestedTableProducer", None, None);
    assert!(
        cyc_nested.assertion && cyc_nested.missing_members.is_empty() && !cyc_nested.uncertain()
    );

    let (uncertain, _) = run_producer(&graph, &facts, "uncertainSharedHelperProducer", None, None);
    assert!(uncertain.uncertain());

    let (seen_hit, _) = run_producer(&graph, &facts, "seenMemoHitProducer", None, None);
    assert!(seen_hit.assertion && seen_hit.missing_members.is_empty() && !seen_hit.uncertain());

    let (race_out, _) = run_producer(
        &graph,
        &facts,
        "deferredMemberBudgetRaceProducer",
        Some(6),
        Some(10),
    );
    assert!(
        !race_out.missing_members.is_empty() && !race_out.uncertain(),
        "sibling dispatcher must still expose unowned member instead of losing the last budget slot"
    );

    let (cov_out, _) = run_producer(
        &graph,
        &facts,
        "coveredDescendantDepthCutoffProducer",
        Some(6),
        None,
    );
    assert!(
        cov_out.assertion && cov_out.missing_members.is_empty() && !cov_out.uncertain(),
        "covered dispatcher must not trigger a false depth cutoff on a longer path"
    );
}
