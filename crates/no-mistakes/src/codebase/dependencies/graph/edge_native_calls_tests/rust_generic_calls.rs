use super::super::ResolvedCallTarget;
use super::rust_test_helpers::native_plan;
use super::{build_native_graph, fixture_dir, has_call_edge, rel, sites_in_caller};

#[test]
fn rust_generic_calls_require_a_concrete_receiver() {
    let root = fixture_dir("rust");
    let file = rel(&root, "crates/app/src/call_scopes.rs");
    let graph = build_native_graph(&root, native_plan());

    for target in ["Service::select", "Service::create"] {
        assert!(has_call_edge(
            &graph,
            &file,
            "concrete_receiver",
            &file,
            target
        ));
    }
    let concrete = sites_in_caller(&graph, &file, "concrete_receiver");
    let glob = sites_in_caller(&graph, &file, "nearer_glob");
    assert_eq!(glob.len(), 2);
    assert!(has_call_edge(
        &graph,
        &file,
        "nearer_glob",
        &file,
        "concrete::Gauge::create"
    ));
    assert_eq!(glob[1].target, ResolvedCallTarget::Unknown);
    let parser = rel(&root, "crates/parser/src/lib.rs");
    assert!(has_call_edge(
        &graph,
        &file,
        "absolute_result",
        &parser,
        "Lens::read"
    ));
    let local = sites_in_caller(&graph, &file, "local_module");
    assert_eq!(local.len(), 2);
    assert!(has_call_edge(
        &graph,
        &file,
        "local_module",
        &file,
        "Beacon::create"
    ));
    assert_eq!(local[1].target, ResolvedCallTarget::Unknown);
    assert!(has_call_edge(
        &graph,
        &file,
        "inner::call",
        &file,
        "inner::Service::create"
    ));
    assert_eq!(
        sites_in_caller(&graph, &file, "outer")[0].target,
        ResolvedCallTarget::Unknown
    );
    let forwarded = sites_in_caller(&graph, &file, "Service::forward");
    assert_eq!(forwarded.len(), 6);
    for site in forwarded {
        if site.source_callee == std::sync::Arc::from("Service::create") {
            assert_eq!(site.target, ResolvedCallTarget::Unknown);
        } else {
            assert!(site.target_node.is_some(), "{}", site.source_callee);
        }
    }
    let imported = sites_in_caller(&graph, &file, "nearer_import");
    assert_eq!(imported.len(), 2);
    assert!(has_call_edge(
        &graph,
        &file,
        "nearer_import",
        &file,
        "Service::create"
    ));
    assert_eq!(imported[1].target, ResolvedCallTarget::Unknown);
    assert!(concrete
        .iter()
        .any(|site| site.source_callee == std::sync::Arc::from("value.select::<u8>")));
    assert!(concrete
        .iter()
        .all(|site| site.rust_unresolved_reason().is_none()));

    for (caller, expected) in [("generic_receiver", 2), ("Dispatch::forward", 1)] {
        let sites = sites_in_caller(&graph, &file, caller);
        assert_eq!(sites.len(), expected);
        assert!(sites
            .iter()
            .all(|site| site.target == ResolvedCallTarget::Unknown
                && site.rust_unresolved_reason().is_some()
                && site.target_node.is_none()));
    }
    let result = sites_in_caller(&graph, &file, "generic_result");
    assert_eq!(result.len(), 2);
    assert!(result
        .iter()
        .any(|site| site.source_callee.ends_with(".select::<u8>") && site.target_node.is_none()));
    assert!(has_call_edge(
        &graph,
        &file,
        "generic_result",
        &file,
        "generic_factory"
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
