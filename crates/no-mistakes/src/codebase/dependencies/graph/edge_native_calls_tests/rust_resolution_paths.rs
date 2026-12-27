use super::super::{GraphBuildPlan, ResolvedCallTarget};
use super::{build_native_graph, fixture_dir, has_call_edge, rel, sites_in_caller};

fn native_plan() -> GraphBuildPlan {
    GraphBuildPlan {
        native_calls: true,
        ..Default::default()
    }
}

#[test]
fn rust_self_paths_self_imports_and_self_as_aliases_resolve() {
    let root = fixture_dir("rust");
    let file = rel(&root, "crates/app/src/resolution_paths.rs");
    let config = rel(&root, "crates/app/src/resolution_paths/config.rs");
    let safe = rel(&root, "crates/app/src/safe_api.rs");
    let glob_api = rel(&root, "crates/app/src/glob_api.rs");
    let graph = build_native_graph(&root, native_plan());

    assert!(has_call_edge(
        &graph,
        &file,
        "SelfClient::make",
        &file,
        "SelfClient::new"
    ));
    let self_site = sites_in_caller(&graph, &file, "SelfClient::make")
        .into_iter()
        .find(|s| s.source_callee == "Self::new")
        .expect("Self::new call site");
    assert!(matches!(
        &self_site.target,
        ResolvedCallTarget::RepositoryFunction { file: f, scope }
            if f == &file && scope == "SelfClient::new"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "SelfClient::make_turbofish",
        &file,
        "SelfClient::make_generic"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "SelfClient::make_with_annotated_receiver",
        &file,
        "SelfClient::ping"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "SelfClient::make_with_unannotated_receiver",
        &file,
        "SelfClient::ping"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "SelfClient::make_with_chained_receiver",
        &file,
        "SelfClient::ping"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "SelfClient::make_in_closure",
        &file,
        "SelfClient::new"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "SelfClient::make_in_macro",
        &file,
        "SelfClient::new"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "SelfClient::qualified_make",
        &file,
        "SelfClient::new"
    ));

    let nested_self_site = graph
        .call_sites_in_file(&file)
        .iter()
        .find(|s| {
            s.source_callee == "Self::new"
                && s.caller
                    .as_deref()
                    .is_some_and(|caller| caller.starts_with("SelfClient::nested_self_scope::nested#b"))
        })
        .expect("nested function Self::new call site");
    assert_eq!(nested_self_site.target, ResolvedCallTarget::Unknown);

    let qualified_impl_site = graph
        .call_sites_in_file(&glob_api)
        .iter()
        .find(|s| s.source_callee == "Self::new")
        .expect("qualified impl Self::new call site");
    assert!(matches!(
        &qualified_impl_site.target,
        ResolvedCallTarget::RepositoryFunction { file: f, scope }
            if f == &glob_api && scope == "GlobClient::new"
    ));

    let trait_self_site = sites_in_caller(&graph, &file, "TraitSelfMake::trait_make")
        .into_iter()
        .find(|s| s.source_callee == "Self::trait_new")
        .expect("trait Self::trait_new call site");
    assert_eq!(trait_self_site.target, ResolvedCallTarget::Unknown);
    let trait_boot_site = sites_in_caller(&graph, &file, "TraitSelfMake::trait_make")
        .into_iter()
        .find(|s| s.source_callee == "Self::trait_boot")
        .expect("trait Self::trait_boot call site");
    assert_eq!(trait_boot_site.target, ResolvedCallTarget::Unknown);

    assert!(has_call_edge(
        &graph,
        &file,
        "calls_config_import",
        &config,
        "config"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_config_path",
        &config,
        "config"
    ));

    let gizmo_site = sites_in_caller(&graph, &file, "calls_external_self_import")
        .into_iter()
        .find(|s| s.source_callee == "gizmo::get")
        .expect("gizmo::get call site");
    // The dependency could export a module named gizmo or just a value.
    assert_eq!(gizmo_site.target, ResolvedCallTarget::Unknown);
    let root_site = sites_in_caller(&graph, &file, "calls_external_self_import")
        .into_iter()
        .find(|s| s.source_callee == "::gizmo::get")
        .expect("absolute gizmo::get call site");
    assert!(matches!(
        &root_site.target,
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: None, .. }
            if specifier == "gizmo" && export_path == "get"
    ));
    let gizmo_value_site = sites_in_caller(&graph, &file, "calls_external_self_import_value")
        .into_iter()
        .find(|s| s.source_callee == "gizmo")
        .expect("gizmo value call site");
    assert!(matches!(
        &gizmo_value_site.target,
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: None, .. }
            if specifier == "gizmo" && export_path == "gizmo"
    ));

    let serde_site = sites_in_caller(&graph, &file, "parses_with_self_import")
        .into_iter()
        .find(|s| s.source_callee == "serde_json::from_str")
        .expect("serde_json::from_str call site");
    assert!(matches!(
        &serde_site.target,
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: None, .. }
            if specifier == "serde_json" && export_path == "from_str"
    ));

    let alias_site = sites_in_caller(&graph, &file, "calls_self_as_alias")
        .into_iter()
        .find(|s| s.source_callee == "api_alias::run")
        .expect("api_alias::run call site");
    assert!(matches!(
        &alias_site.target,
        ResolvedCallTarget::ModuleExport { repository_target: Some((f, s)), .. }
            if f == &safe && s == "run"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_self_as_alias",
        &safe,
        "run"
    ));
}

#[test]
fn rust_workspace_self_import_prefers_module_over_crate_root_item() {
    let root = fixture_dir("rust");
    let file = rel(&root, "crates/app/src/workspace_crate_paths.rs");
    let parser_lib = rel(&root, "crates/parser/src/lib.rs");
    let graph = build_native_graph(&root, native_plan());

    // `use parser::parser` imports the module, so `parser::parse()` is the
    // module's function, not the crate root's same-named function.
    assert!(has_call_edge(
        &graph,
        &file,
        "runs_workspace_module",
        &parser_lib,
        "parser::parse"
    ));
    let site = sites_in_caller(&graph, &file, "runs_workspace_module")
        .into_iter()
        .find(|s| s.source_callee == "parser::parse")
        .expect("parser::parse call site");
    assert!(matches!(
        &site.target,
        ResolvedCallTarget::ModuleExport { repository_target: Some((f, s)), .. }
            if f == &parser_lib && s == "parser::parse"
    ));
}

#[test]
fn rust_self_in_generic_impl_resolves_associated_functions() {
    let root = fixture_dir("rust");
    let file = rel(&root, "crates/app/src/glob_api.rs");
    let graph = build_native_graph(&root, native_plan());
    let caller = "Wrapper::make";

    for target in ["Wrapper::new", "Wrapper::helper"] {
        assert!(has_call_edge(&graph, &file, caller, &file, target));
    }
    // The same module also declares a free helper.
    assert!(!has_call_edge(&graph, &file, caller, &file, "helper"));
}
