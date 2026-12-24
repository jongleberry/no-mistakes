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
    // The same-named function in `glob_private` is private to its module, so
    // the glob does not import it and `helper` stays a unique match.
    assert!(!has_call_edge(
        &graph,
        &file,
        "calls_unique_glob",
        &rel(&root, "crates/app/src/glob_private.rs"),
        "helper"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_inner_block_decided_glob",
        &glob_api,
        "helper"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_crate_visible_glob",
        &glob_api,
        "crate_visible_helper"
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
        "calls_self_as_glob",
        &rel(&root, "crates/app/src/glob_alias_api.rs"),
        "alias_only_helper"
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
        "calls_config_glob",
        &rel(&root, "crates/app/src/resolution_paths/config.rs"),
        "config_helper"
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
    // `pub(super)` in a crate-root child module is visible across the crate.
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_super_visible_glob",
        &glob_api,
        "super_visible_helper"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_unrestricted_twin_glob",
        &rel(&root, "crates/app/src/resolution_paths/restricted_target.rs"),
        "unrestricted_twin"
    ));
    // A single decided match settles the level even though the same-level
    // external glob cannot be decided.
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_same_level_mixed_glob",
        &safe_api,
        "run"
    ));
}

#[test]
fn rust_trait_impl_methods_resolve_through_globs() {
    let root = fixture_dir("rust");
    let file = rel(&root, "crates/app/src/trait_glob_calls.rs");
    let trait_api = rel(&root, "crates/app/src/trait_api.rs");
    let graph = build_native_graph(&root, native_plan());

    // Trait-impl functions carry no visibility of their own; the visibility
    // of the implementing type decides, so the glob reaches them.
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_trait_impl_assoc",
        &trait_api,
        "TraitClient::default"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_trait_impl_method",
        &trait_api,
        "TraitClient::describe"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_trait_default_static",
        &trait_api,
        "Describe::blank"
    ));
}

#[test]
fn rust_local_enum_glob_does_not_hide_outer_glob() {
    let root = fixture_dir("rust");
    let file = rel(&root, "crates/app/src/enum_glob_scope.rs");
    let graph = build_native_graph(&root, native_plan());

    // The inner `use Token::*` brings in variants only, so `scan` still
    // resolves through the outer `use super::*`.
    assert!(has_call_edge(
        &graph,
        &file,
        "checks::reads_plus",
        &file,
        "scan"
    ));
    // The inner enum glob supplies the variant `Minus` itself, which shadows
    // the outer glob's same-named function: no edge is invented for it.
    assert!(!has_call_edge(
        &graph,
        &file,
        "checks::calls_variant_name",
        &file,
        "Minus"
    ));
}
