use super::super::{DepGraph, GraphBuildPlan, ResolvedCallTarget};
use super::{build_native_graph, fixture_dir, rel, sites_in_caller};
use std::path::Path;

fn native_plan() -> GraphBuildPlan {
    GraphBuildPlan {
        native_calls: true,
        ..Default::default()
    }
}

fn assert_broken_and_healthy_pair(
    graph: &DepGraph,
    file: &Path,
    broken_scope: &str,
    healthy_scope: &str,
    label: &str,
) {
    let broken_call = sites_in_caller(graph, file, broken_scope)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("{label}: expected call site in broken `{broken_scope}`"));
    let broken_gaps =
        graph.relevant_native_syntax_gaps(file, Some(broken_scope), broken_call.offset as usize);
    assert!(
        !broken_gaps.is_empty(),
        "{label}: call outside error range in `{broken_scope}` must stay uncertain"
    );
    assert!(
        broken_gaps.iter().any(|g| {
            !(g.start_byte <= broken_call.offset as usize
                && broken_call.offset as usize <= g.end_byte)
        }),
        "{label}: test call in `{broken_scope}` must sit outside the gap byte range"
    );

    let healthy_call = sites_in_caller(graph, file, healthy_scope)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("{label}: expected call site in healthy `{healthy_scope}`"));
    let healthy_gaps =
        graph.relevant_native_syntax_gaps(file, Some(healthy_scope), healthy_call.offset as usize);
    assert!(
        healthy_gaps.is_empty(),
        "{label}: healthy sibling `{healthy_scope}` must not inherit gap from `{broken_scope}`: {healthy_gaps:?}"
    );
}

fn local_target_scopes(graph: &DepGraph, file: &Path, caller: &str) -> Vec<String> {
    sites_in_caller(graph, file, caller)
        .into_iter()
        .filter_map(|s| match &s.target {
            ResolvedCallTarget::RepositoryFunction { scope, .. } => Some(scope.to_string()),
            _ => None,
        })
        .collect()
}

#[test]
fn swift_local_function_syntax_gaps_match_exact_scopes_without_sibling_leak() {
    let root = fixture_dir("swift");
    let file = rel(
        &root,
        "Packages/DemoPkg/Sources/App/LocalFnSyntaxGaps.swift",
    );
    let graph = build_native_graph(&root, native_plan());

    let outer = local_target_scopes(&graph, &file, "nestedLocalGapHost");
    assert_eq!(outer.len(), 1);
    let nested = local_target_scopes(&graph, &file, &outer[0]);
    assert_eq!(nested.len(), 2);
    assert_broken_and_healthy_pair(&graph, &file, &nested[0], &nested[1], "swift nested local");

    for (caller, label) in [
        ("siblingLocalGapHost", "swift sibling locals"),
        ("closureInLocalGapHost", "swift closure in local"),
        ("MethodLocalGapHost.run", "swift method local"),
    ] {
        let scopes = local_target_scopes(&graph, &file, caller);
        assert_eq!(scopes.len(), 2, "{label}: expected 2 local scopes");
        assert_broken_and_healthy_pair(&graph, &file, &scopes[0], &scopes[1], label);
    }

    let unnameable_sites = sites_in_caller(&graph, &file, "unnameableLocalGapHost");
    assert!(!unnameable_sites.is_empty());
    let offset = unnameable_sites[0].offset as usize;
    assert!(
        !graph
            .relevant_native_syntax_gaps(&file, Some("unnameableLocalGapHost"), offset)
            .is_empty(),
        "unnameable local fn error must mark enclosing host uncertain"
    );
}

#[test]
fn rust_local_function_syntax_gaps_match_exact_scopes_without_sibling_leak() {
    let root = fixture_dir("rust");
    let file = rel(&root, "crates/app/src/local_fn_syntax_gaps.rs");
    let graph = build_native_graph(&root, native_plan());

    let outer = local_target_scopes(&graph, &file, "nested_local_gap_host");
    assert_eq!(outer.len(), 1);
    let nested = local_target_scopes(&graph, &file, &outer[0]);
    assert_eq!(nested.len(), 2);
    assert_broken_and_healthy_pair(&graph, &file, &nested[0], &nested[1], "rust nested local");

    for (caller, label) in [
        ("sibling_local_gap_host", "rust sibling locals"),
        ("closure_in_local_gap_host", "rust closure in local"),
        ("MethodLocalGapHost::run", "rust method local"),
    ] {
        let scopes = local_target_scopes(&graph, &file, caller);
        assert_eq!(scopes.len(), 2, "{label}: expected 2 local scopes");
        assert_broken_and_healthy_pair(&graph, &file, &scopes[0], &scopes[1], label);
    }

    let unnameable_sites = sites_in_caller(&graph, &file, "unnameable_local_gap_host");
    assert!(!unnameable_sites.is_empty());
    let offset = unnameable_sites[0].offset as usize;
    assert!(
        !graph
            .relevant_native_syntax_gaps(&file, Some("unnameable_local_gap_host"), offset)
            .is_empty(),
        "unnameable local fn error must mark enclosing host uncertain"
    );
}
