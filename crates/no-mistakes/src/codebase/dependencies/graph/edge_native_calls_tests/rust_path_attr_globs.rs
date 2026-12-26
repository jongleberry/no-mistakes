use super::rust_test_helpers::{call_site, candidate_functions, native_plan};
use super::{build_native_graph, fixture_dir, has_call_edge, rel};

#[test]
fn glob_over_cfg_module_pair_keeps_both_candidates() {
    let root = fixture_dir("rust-path-attr");
    let service = rel(&root, "src/service.rs");
    let service_caller = rel(&root, "src/service_caller.rs");
    let clock = rel(&root, "src/service/clock.rs");
    let fake_clock = rel(&root, "src/service/fake_clock.rs");
    let graph = build_native_graph(&root, native_plan());

    let mut expected = vec![
        (clock.clone(), "now".to_string()),
        (fake_clock.clone(), "now".to_string()),
    ];
    expected.sort();

    for (caller_file, caller, source_callee) in [
        (&service, "tick_via_glob", "now"),
        (&service_caller, "call_reexported_cfg_glob", "now"),
    ] {
        assert!(!has_call_edge(&graph, caller_file, caller, &clock, "now"));
        assert!(!has_call_edge(
            &graph,
            caller_file,
            caller,
            &fake_clock,
            "now"
        ));
        let hit = call_site(&graph, caller_file, caller, source_callee);
        assert!(hit.has_unknown_target(), "{caller} should stay unknown");
        assert_eq!(candidate_functions(hit), expected, "{caller} candidates");
        assert_eq!(hit.target_nodes().count(), 2, "{caller} candidate nodes");
    }

    assert!(has_call_edge(
        &graph,
        &service,
        "tick_via_single_glob",
        &service,
        "steady_clock::steady_now",
    ));
}

#[test]
fn mod_inside_path_loaded_file_resolves_from_parent_folder() {
    let root = fixture_dir("rust-path-attr");
    let parser_tests = rel(&root, "src/parser_tests.rs");
    let real_support = rel(&root, "src/support.rs");
    let wrong_support = rel(&root, "src/parser_tests/support.rs");
    let plain_child = rel(&root, "src/parser/plain_child.rs");
    let plain_support = rel(&root, "src/parser/plain_child/support.rs");
    let decoy_support = rel(&root, "src/parser/support.rs");
    let graph = build_native_graph(&root, native_plan());

    assert!(
        has_call_edge(
            &graph,
            &parser_tests,
            "runs_path_loaded_child",
            &real_support,
            "probe"
        ),
        "expected edge to src/support.rs::probe"
    );
    assert!(
        !has_call_edge(
            &graph,
            &parser_tests,
            "runs_path_loaded_child",
            &wrong_support,
            "probe"
        ),
        "must not link to decoy src/parser_tests/support.rs::probe"
    );

    assert!(
        has_call_edge(
            &graph,
            &plain_child,
            "runs_plain_child",
            &plain_support,
            "probe"
        ),
        "expected edge to src/parser/plain_child/support.rs::probe"
    );
    assert!(
        !has_call_edge(
            &graph,
            &plain_child,
            "runs_plain_child",
            &decoy_support,
            "probe"
        ),
        "must not link to decoy src/parser/support.rs::probe"
    );
}
