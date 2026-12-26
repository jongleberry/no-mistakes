use super::rust_test_helpers::{call_site, candidate_functions, native_plan};
use super::{build_native_graph, fixture_dir, has_call_edge, rel};

#[test]
fn inline_cfg_modules_keep_all_reexport_and_item_candidates() {
    let root = fixture_dir("rust-cfg-and-deps");
    let file = rel(&root, "crates/consumer/src/inline_cfg.rs");
    let unix_impl = rel(&root, "crates/consumer/src/unix_impl.rs");
    let other_impl = rel(&root, "crates/consumer/src/other_impl.rs");
    let shared_impl = rel(&root, "crates/consumer/src/shared_impl.rs");
    let graph = build_native_graph(&root, native_plan());

    let mut both = vec![
        (unix_impl.clone(), "now".to_string()),
        (other_impl.clone(), "now".to_string()),
    ];
    both.sort();

    for (caller, source_callee) in [("read_time", "sys::now"), ("read_via_glob", "now")] {
        assert!(!has_call_edge(&graph, &file, caller, &unix_impl, "now"));
        assert!(!has_call_edge(&graph, &file, caller, &other_impl, "now"));
        let call = call_site(&graph, &file, caller, source_callee);
        assert!(call.has_unknown_target(), "{caller} should stay unknown");
        assert_eq!(candidate_functions(call), both, "{caller} candidates");
        assert_eq!(call.target_nodes().count(), 2, "{caller} node count");
    }

    assert!(!has_call_edge(
        &graph,
        &file,
        "read_mixed",
        &file,
        "mixed_sys::now"
    ));
    assert!(!has_call_edge(
        &graph,
        &file,
        "read_mixed",
        &other_impl,
        "now"
    ));
    let mixed = call_site(&graph, &file, "read_mixed", "mixed_sys::now");
    assert!(mixed.has_unknown_target());
    let mut expected_mixed = vec![
        (file.clone(), "mixed_sys::now".to_string()),
        (other_impl, "now".to_string()),
    ];
    expected_mixed.sort();
    assert_eq!(candidate_functions(mixed), expected_mixed);

    assert!(has_call_edge(
        &graph,
        &file,
        "read_steady",
        &shared_impl,
        "steady"
    ));
    assert!(!call_site(&graph, &file, "read_steady", "shared_sys::steady").has_unknown_target());
}

#[test]
fn self_named_import_over_cfg_pair_does_not_link_to_crate_root() {
    let root = fixture_dir("rust-cfg-and-deps");
    let file = rel(&root, "crates/consumer/src/self_named_cfg.rs");
    let router_lib = rel(&root, "crates/router/src/lib.rs");
    let router_a = rel(&root, "crates/router/src/router_a.rs");
    let router_b = rel(&root, "crates/router/src/router_b.rs");
    let graph = build_native_graph(&root, native_plan());

    assert!(!has_call_edge(
        &graph,
        &file,
        "calls_cfg_module_via_self_import",
        &router_lib,
        "dispatch"
    ));
    let call = call_site(
        &graph,
        &file,
        "calls_cfg_module_via_self_import",
        "router::dispatch",
    );
    assert!(call.has_unknown_target());
    let mut expected = vec![
        (router_a, "dispatch".to_string()),
        (router_b, "dispatch".to_string()),
    ];
    expected.sort();
    assert_eq!(candidate_functions(call), expected);

    assert!(has_call_edge(
        &graph,
        &file,
        "calls_crate_root_without_import",
        &router_lib,
        "dispatch"
    ));
    assert!(!call_site(
        &graph,
        &file,
        "calls_crate_root_without_import",
        "router::dispatch"
    )
    .has_unknown_target());
}
