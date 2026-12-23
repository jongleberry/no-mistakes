use super::super::{GraphBuildPlan, ResolvedCallTarget};
use super::{build_native_graph, fixture_dir, has_call_edge, rel, sites_in_caller};

fn native_plan() -> GraphBuildPlan {
    GraphBuildPlan {
        native_calls: true,
        ..Default::default()
    }
}

#[test]
fn rust_repository_globs_leave_ambiguous_missing_and_shadowed_matches_unknown() {
    let root = fixture_dir("rust");
    let file = rel(&root, "crates/app/src/resolution_paths.rs");
    let glob_api = rel(&root, "crates/app/src/glob_api.rs");
    let glob_left = rel(&root, "crates/app/src/glob_left.rs");
    let glob_right = rel(&root, "crates/app/src/glob_right.rs");
    let graph = build_native_graph(&root, native_plan());

    let qualified = sites_in_caller(&graph, &file, "calls_qualified_path")
        .into_iter()
        .find(|s| s.source_callee == "<SelfClient as QualifiedMake>::qualified_make")
        .expect("qualified path call site");
    assert_eq!(qualified.target, ResolvedCallTarget::Unknown);
    assert!(!has_call_edge(
        &graph,
        &file,
        "calls_qualified_path",
        &glob_api,
        "qualified_make"
    ));

    let ambiguous = sites_in_caller(&graph, &file, "calls_ambiguous_glob")
        .into_iter()
        .find(|s| s.source_callee == "duplicate")
        .expect("duplicate call site");
    assert_eq!(ambiguous.target, ResolvedCallTarget::Unknown);
    assert!(ambiguous.target_node.is_none());
    assert!(!has_call_edge(
        &graph,
        &file,
        "calls_ambiguous_glob",
        &glob_left,
        "duplicate"
    ));
    assert!(!has_call_edge(
        &graph,
        &file,
        "calls_ambiguous_glob",
        &glob_right,
        "duplicate"
    ));

    let private_transitive = sites_in_caller(&graph, &file, "calls_private_transitive_glob")
        .into_iter()
        .find(|s| s.source_callee == "private_forwarded_helper")
        .expect("private transitive glob call site");
    assert_eq!(private_transitive.target, ResolvedCallTarget::Unknown);

    let missing = sites_in_caller(&graph, &file, "calls_missing_glob")
        .into_iter()
        .find(|s| s.source_callee == "missing_helper")
        .expect("missing glob call site");
    assert_eq!(missing.target, ResolvedCallTarget::Unknown);

    let unresolved = sites_in_caller(&graph, &file, "calls_unresolved_glob")
        .into_iter()
        .find(|s| s.source_callee == "missing_helper")
        .expect("unresolved glob call site");
    assert_eq!(unresolved.target, ResolvedCallTarget::Unknown);

    let shadowed = sites_in_caller(&graph, &file, "glob_shadowed_by_parameter")
        .into_iter()
        .find(|s| s.source_callee == "helper")
        .expect("shadowed helper call site");
    assert_eq!(shadowed.target, ResolvedCallTarget::Unknown);
    assert!(!has_call_edge(
        &graph,
        &file,
        "glob_shadowed_by_parameter",
        &glob_api,
        "helper"
    ));

    let external = sites_in_caller(&graph, &file, "calls_external_glob")
        .into_iter()
        .find(|s| s.source_callee == "from_str")
        .expect("external glob call site");
    assert_eq!(external.target, ResolvedCallTarget::Unknown);

    let private_reexport = sites_in_caller(&graph, &file, "calls_private_named_reexport")
        .into_iter()
        .find(|s| s.source_callee == "privately_reexported_helper")
        .expect("private named re-export call site");
    assert_eq!(private_reexport.target, ResolvedCallTarget::Unknown);
    assert!(!has_call_edge(
        &graph,
        &file,
        "calls_private_named_reexport",
        &glob_api,
        "helper"
    ));

    let inner_block = sites_in_caller(&graph, &file, "calls_inner_block_external_glob")
        .into_iter()
        .find(|s| s.source_callee == "helper")
        .expect("inner block glob call site");
    assert_eq!(inner_block.target, ResolvedCallTarget::Unknown);
    assert!(!has_call_edge(
        &graph,
        &file,
        "calls_inner_block_external_glob",
        &glob_api,
        "helper"
    ));

    // `pub(self)` reads as private, so the item never leaves its module.
    let self_visible = sites_in_caller(&graph, &file, "calls_self_visible_glob")
        .into_iter()
        .find(|s| s.source_callee == "self_visible_helper")
        .expect("self-visible call site");
    assert_eq!(self_visible.target, ResolvedCallTarget::Unknown);

    // A private associated function is not a candidate even though the glob
    // imports its type.
    let hidden_method = sites_in_caller(&graph, &file, "calls_private_glob_method")
        .into_iter()
        .find(|s| s.source_callee == "GlobClient::hidden_method")
        .expect("hidden method call site");
    assert_eq!(hidden_method.target, ResolvedCallTarget::Unknown);

    // `pub(in path)` restricted visibility is not evaluated, so the candidate
    // stays `Unknown` instead of resolving or counting as hidden.
    let restricted = sites_in_caller(&graph, &file, "calls_path_restricted_glob")
        .into_iter()
        .find(|s| s.source_callee == "path_restricted_helper")
        .expect("path-restricted call site");
    assert_eq!(restricted.target, ResolvedCallTarget::Unknown);
}
