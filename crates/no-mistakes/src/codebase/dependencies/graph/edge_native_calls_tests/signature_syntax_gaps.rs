use super::super::{DepGraph, GraphBuildPlan, ResolvedCallTarget};
use super::{build_native_graph, fixture_dir, rel, sites_in_caller};
use std::path::Path;

fn native_plan() -> GraphBuildPlan {
    GraphBuildPlan {
        native_calls: true,
        ..Default::default()
    }
}

fn assert_broken_and_healthy(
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
        "{label}: call in broken `{broken_scope}` must stay uncertain"
    );
    assert!(
        broken_gaps.iter().all(|g| !g.affects_file_scope),
        "{label}: gap for `{broken_scope}` must not affect file scope: {broken_gaps:?}"
    );
    assert!(
        broken_gaps
            .iter()
            .any(|g| g.enclosing_scope.as_deref() == Some(broken_scope)),
        "{label}: expected gap scoped to `{broken_scope}`, got {broken_gaps:?}"
    );

    let healthy_call = sites_in_caller(graph, file, healthy_scope)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("{label}: expected call site in healthy `{healthy_scope}`"));
    let healthy_gaps =
        graph.relevant_native_syntax_gaps(file, Some(healthy_scope), healthy_call.offset as usize);
    assert!(
        healthy_gaps.is_empty(),
        "{label}: healthy sibling `{healthy_scope}` must stay certain, got {healthy_gaps:?}"
    );
}

fn assert_top_level_sig_affects_file(
    sub: &str,
    rel_path: &str,
    broken_scope: &str,
    sibling_scope: &str,
) {
    let root = fixture_dir(sub);
    let file = rel(&root, rel_path);
    let graph = build_native_graph(&root, native_plan());

    let gaps = graph.native_syntax_gaps(&file);
    assert!(
        gaps.iter()
            .any(|g| g.affects_file_scope && g.enclosing_scope.as_deref() == Some(broken_scope)),
        "top-level {sub} signature error must set affects_file_scope on `{broken_scope}`: {gaps:?}"
    );
    let sibling = sites_in_caller(&graph, &file, sibling_scope);
    assert_eq!(sibling.len(), 1);
    assert!(
        !graph
            .relevant_native_syntax_gaps(&file, Some(sibling_scope), sibling[0].offset as usize)
            .is_empty(),
        "sibling `{sibling_scope}` after top-level {sub} signature error must stay uncertain"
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
fn rust_broken_method_and_nested_signatures_stay_scoped() {
    let root = fixture_dir("rust");
    let file = rel(&root, "crates/app/src/signature_syntax_gaps.rs");
    let graph = build_native_graph(&root, native_plan());

    for (broken, healthy, label) in [
        ("ImplSigHost::broken_sig", "ImplSigHost::healthy_sibling", "rust impl method sig"),
        ("TraitSigHost::broken_sig", "TraitSigHost::healthy_sibling", "rust trait method sig"),
        ("mod_sig_host::broken_sig", "mod_sig_host::healthy_sibling", "rust mod fn sig"),
        ("ClosureMethodSigHost::broken_closure", "ClosureMethodSigHost::healthy_sibling", "rust closure in method"),
        ("BodyMethodGapHost::broken_body", "BodyMethodGapHost::healthy_sibling", "rust body in method"),
    ] {
        assert_broken_and_healthy(&graph, &file, broken, healthy, label);
    }

    let nested = local_target_scopes(&graph, &file, "nested_sig_host");
    assert_eq!(nested.len(), 2, "expected broken and healthy nested fns");
    assert_broken_and_healthy(&graph, &file, &nested[0], &nested[1], "rust nested fn sig");

    let top = sites_in_caller(&graph, &file, "healthy_top_level");
    assert_eq!(top.len(), 1);
    assert!(
        graph
            .relevant_native_syntax_gaps(&file, Some("healthy_top_level"), top[0].offset as usize)
            .is_empty(),
        "healthy top-level fn must not inherit method/nested signature gaps"
    );
}

#[test]
fn rust_top_level_signature_error_still_affects_file() {
    assert_top_level_sig_affects_file(
        "rust",
        "crates/app/src/top_level_signature_gap.rs",
        "broken_top_sig",
        "sibling_after_top_sig",
    );

    let root = fixture_dir("rust");
    let file = rel(&root, "crates/app/src/top_level_file_gaps.rs");
    let graph = build_native_graph(&root, native_plan());
    let gaps = graph.native_syntax_gaps(&file);
    assert!(
        gaps.iter()
            .filter(|g| g.affects_file_scope && g.enclosing_scope.is_none())
            .count()
            >= 2,
        "broken use and unnameable top-level fn must affect file scope with None: {gaps:?}"
    );
}

#[test]
fn swift_broken_method_and_nested_signatures_stay_scoped() {
    let root = fixture_dir("swift");
    let file = rel(&root, "Packages/DemoPkg/Sources/App/SignatureSyntaxGaps.swift");
    let graph = build_native_graph(&root, native_plan());

    for (broken, healthy, label) in [
        ("ClassSigHost.brokenSig", "ClassSigHost.healthySibling", "swift class method sig"),
        ("StructSigHost.brokenSig", "StructSigHost.healthySibling", "swift struct method sig"),
        ("EnumSigHost.brokenSig", "EnumSigHost.healthySibling", "swift enum method sig"),
        ("ActorSigHost.brokenSig", "ActorSigHost.healthySibling", "swift actor method sig"),
        ("ExtSigBase.brokenSig", "ExtSigBase.healthySibling", "swift extension method sig"),
        ("ClosureMethodSigHost.brokenClosure", "ClosureMethodSigHost.healthySibling", "swift closure in method"),
        ("BodyMethodGapHost.brokenBody", "BodyMethodGapHost.healthySibling", "swift body in method"),
    ] {
        assert_broken_and_healthy(&graph, &file, broken, healthy, label);
    }

    let nested = local_target_scopes(&graph, &file, "nestedSigHost");
    assert_eq!(nested.len(), 2, "expected broken and healthy nested fns");
    assert_broken_and_healthy(&graph, &file, &nested[0], &nested[1], "swift nested fn sig");

    let top = sites_in_caller(&graph, &file, "healthyTopLevel");
    assert_eq!(top.len(), 1);
    assert!(
        graph
            .relevant_native_syntax_gaps(&file, Some("healthyTopLevel"), top[0].offset as usize)
            .is_empty(),
        "healthy top-level fn must not inherit method/nested signature gaps"
    );
}

#[test]
fn swift_top_level_signature_error_still_affects_file() {
    assert_top_level_sig_affects_file(
        "swift",
        "Packages/DemoPkg/Sources/App/TopLevelSignatureGap.swift",
        "brokenTopSig",
        "siblingAfterTopSig",
    );
}
