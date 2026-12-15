use crate::codebase::rules::coverage_producer_assertion_owner::builtins;
use crate::fx::FxHashSet;
use crate::codebase::rules::coverage_producer_assertion_owner::DepGraph;
use crate::codebase::rules::coverage_producer_assertion_owner::NodeId;
use crate::codebase::rules::coverage_producer_assertion_owner::ResolvedCallSite;
use crate::codebase::rules::coverage_producer_assertion_owner::config;
use crate::codebase::rules::coverage_producer_assertion_owner::source;
use crate::codebase::rules::coverage_producer_assertion_owner::table_paths;
use crate::codebase::rules::coverage_producer_assertion_owner::traversal;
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

fn run_producer_mode(
    graph: &DepGraph,
    facts: &crate::codebase::ts_source::facts::TsFactMap,
    file_name: &str,
    symbol: &str,
    max_depth: Option<usize>,
    max_nodes: Option<usize>,
    memo_enabled: bool,
) -> (traversal::Outcome, usize) {
    let options = Options {
        producers: vec![config::Function {
            file: file_name.into(),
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
                    if file.ends_with(file_name) && name.as_ref() == symbol
            )
        })
        .cloned()
        .unwrap_or_else(|| panic!("missing producer node {file_name}#{symbol}"));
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
    let outcome = traversal::counted::analyze_counted(
        &node,
        &options,
        graph,
        facts,
        (&sites, &calls),
        (&[], &paths),
        (memo_enabled, &mut visits),
    );
    (outcome, visits)
}

fn run_producer(
    graph: &DepGraph,
    facts: &crate::codebase::ts_source::facts::TsFactMap,
    symbol: &str,
    max_depth: Option<usize>,
    max_nodes: Option<usize>,
) -> (traversal::Outcome, usize) {
    run_producer_mode(
        graph,
        facts,
        "shared-helper-chain.mts",
        symbol,
        max_depth,
        max_nodes,
        true,
    )
}

#[test]
fn runner_members_reuse_shared_helper_chain_traversal() {
    let (graph, facts) = setup();

    // 32 members -> 60-helper chain: without memoization this visits ~1,954 nodes.
    let (out, visits) = run_producer(&graph, &facts, "sharedChainProducer", None, None);
    let (unmemo, unmemo_visits) = run_producer_mode(
        &graph,
        &facts,
        "shared-helper-chain.mts",
        "sharedChainProducer",
        None,
        None,
        false,
    );
    assert!(out.assertion && out.missing_members.is_empty() && !out.uncertain());
    assert_eq!(out.assertion, unmemo.assertion);
    assert!(
        visits < 120 && unmemo_visits > 1900,
        "expected shared 60-helper chain reuse, memo={visits} vs unmemo={unmemo_visits}"
    );

    // Node-limited shared chain (depth-complete) reuses summaries across all 32 members.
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
    assert!(depth_out.uncertain());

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
    assert!(!race_out.missing_members.is_empty() && !race_out.uncertain());

    let (cov_out, _) = run_producer(
        &graph,
        &facts,
        "coveredDescendantDepthCutoffProducer",
        Some(6),
        None,
    );
    assert!(cov_out.assertion && cov_out.missing_members.is_empty() && !cov_out.uncertain());

    let (shorter_ok, _) =
        run_producer(&graph, &facts, "depthCutoffShorterPathOwned", Some(10), None);
    assert!(shorter_ok.assertion && shorter_ok.missing_members.is_empty() && !shorter_ok.uncertain());

    let (shorter_miss, _) =
        run_producer(&graph, &facts, "depthCutoffShorterPathUnowned", Some(10), None);
    assert_eq!(shorter_miss.missing_members.len(), 1);
    assert!(!shorter_miss.uncertain());

    let (nested_short, _) =
        run_producer(&graph, &facts, "shorterPathNestedTableProducer", Some(8), None);
    assert_eq!(nested_short.missing_members.len(), 1);
    assert!(!nested_short.uncertain());

    let (cov_free, _) =
        run_producer(&graph, &facts, "coveredTableFreePathsProducer", Some(5), None);
    assert!(cov_free.assertion && cov_free.missing_members.is_empty() && !cov_free.uncertain());
}

#[test]
fn differential_memo_matches_unmemoized_across_depths_and_budgets() {
    let (graph, facts) = setup();
    let producers = [
        ("shared-helper-chain.mts", "shallowAndDeepDepthProducer"),
        ("shared-helper-chain.mts", "distinctBoundCallbacksProducer"),
        ("shared-helper-chain.mts", "cyclicOwnedSharedProducer"),
        ("shared-helper-chain.mts", "cyclicUnownedSharedProducer"),
        ("shared-helper-chain.mts", "nestedTableChainProducer"),
        ("shared-helper-chain.mts", "cyclicNestedTableProducer"),
        ("shared-helper-chain.mts", "uncertainSharedHelperProducer"),
        ("shared-helper-chain.mts", "seenMemoHitProducer"),
        ("shared-helper-chain.mts", "deferredMemberBudgetRaceProducer"),
        ("shared-helper-chain.mts", "coveredDescendantDepthCutoffProducer"),
        ("shared-helper-chain.mts", "depthCutoffShorterPathOwned"),
        ("shared-helper-chain.mts", "depthCutoffShorterPathUnowned"),
        ("shared-helper-chain.mts", "shorterPathNestedTableProducer"),
        ("shared-helper-chain.mts", "coveredTableFreePathsProducer"),
        ("review-table-proofs.mts", "equivalentMemberProofs"),
        ("review-table-proofs.mts", "shallowerMemberProof"),
        ("review-table-proofs.mts", "tooDeepMemberProof"),
        ("review-table-proofs.mts", "recursiveTable"),
        ("review-table-proofs.mts", "groundedRecursiveTable"),
        ("review-table-proofs.mts", "sharedOrdinaryAndRequiredVisit"),
    ];
    let depths = [
        Some(1),
        Some(2),
        Some(3),
        Some(4),
        Some(5),
        Some(6),
        Some(8),
        Some(10),
        Some(12),
        None,
    ];
    let budgets = [Some(1), Some(6), Some(10), None];
    for (file, symbol) in producers {
        for &max_depth in &depths {
            for &max_nodes in &budgets {
                let (memo, _) =
                    run_producer_mode(&graph, &facts, file, symbol, max_depth, max_nodes, true);
                let (base, _) =
                    run_producer_mode(&graph, &facts, file, symbol, max_depth, max_nodes, false);
                assert_eq!(
                    (
                        memo.assertion,
                        &memo.missing_members,
                        memo.unresolved_members,
                        memo.uncertain(),
                        &memo.causes,
                        &memo.source_failures,
                    ),
                    (
                        base.assertion,
                        &base.missing_members,
                        base.unresolved_members,
                        base.uncertain(),
                        &base.causes,
                        &base.source_failures,
                    ),
                    "divergence on {file}#{symbol} at max_depth={max_depth:?} max_nodes={max_nodes:?}"
                );
            }
        }
    }
}
