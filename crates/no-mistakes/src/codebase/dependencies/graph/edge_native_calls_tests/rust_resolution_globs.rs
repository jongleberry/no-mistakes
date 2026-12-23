use super::super::{GraphBuildPlan, ResolvedCallTarget};
use super::{build_native_graph, fixture_dir, has_call_edge, rel, sites_in_caller};

fn native_plan() -> GraphBuildPlan {
    GraphBuildPlan {
        native_calls: true,
        ..Default::default()
    }
}

#[test]
fn rust_repository_globs_resolve_unique_unshadowed_matches() {
    let root = fixture_dir("rust");
    let file = rel(&root, "crates/app/src/resolution_paths.rs");
    let glob_api = rel(&root, "crates/app/src/glob_api.rs");
    let glob_left = rel(&root, "crates/app/src/glob_left.rs");
    let glob_right = rel(&root, "crates/app/src/glob_right.rs");
    let safe_api = rel(&root, "crates/app/src/safe_api.rs");
    let graph = build_native_graph(&root, native_plan());

    assert!(has_call_edge(
        &graph,
        &file,
        "calls_dotted_self_alias",
        &safe_api,
        "run"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_unique_glob",
        &glob_api,
        "helper"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_glob_type",
        &glob_api,
        "GlobClient::new"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "tests::runs_parent_helper",
        &file,
        "parent_helper"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "tests::nested::runs_nested_parent_helper",
        &file,
        "parent_helper"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_inline_glob",
        &file,
        "inline_glob::inline_helper"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_public_glob_reexport",
        &rel(&root, "crates/app/src/resolution_paths/transitive_source.rs"),
        "public_forwarded_helper"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_dotted_self_glob",
        &file,
        "inline_glob::inline_dotted_helper"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_named_import_shadow",
        &glob_left,
        "duplicate"
    ));
    assert!(!has_call_edge(
        &graph,
        &file,
        "calls_named_import_shadow",
        &glob_right,
        "duplicate"
    ));

    let local_shadow = sites_in_caller(&graph, &file, "calls_local_function_shadow")
        .into_iter()
        .find(|s| s.source_callee == "helper")
        .expect("local helper call site");
    assert!(matches!(
        &local_shadow.target,
        ResolvedCallTarget::RepositoryFunction { file: f, scope }
            if f == &file && scope.starts_with("calls_local_function_shadow::helper#b")
    ));
    assert!(!has_call_edge(
        &graph,
        &file,
        "calls_local_function_shadow",
        &glob_api,
        "helper"
    ));

    assert!(has_call_edge(
        &graph,
        &file,
        "calls_bare_list_alias",
        &rel(&root, "crates/app/src/resolution_paths/config.rs"),
        "config"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_nested_scoped_alias",
        &rel(&root, "crates/app/src/safe_api.rs"),
        "run"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_self_module_alias",
        &file,
        "parent_helper"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "glob_after_return",
        &glob_api,
        "helper"
    ));
}
