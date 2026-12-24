use super::super::GraphBuildPlan;
use super::{build_native_graph, fixture_dir, has_call_edge, rel};

fn native_plan() -> GraphBuildPlan {
    GraphBuildPlan {
        native_calls: true,
        ..Default::default()
    }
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
        "calls_trait_default_method",
        &trait_api,
        "Describe::label"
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
