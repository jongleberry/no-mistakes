use super::super::{GraphBuildPlan, KnownCallTargetRef, ResolvedCallSite};
use super::{build_native_graph, fixture_dir, has_call_edge, rel, sites_in_caller};
use std::path::PathBuf;

fn functions(site: &ResolvedCallSite) -> Vec<(PathBuf, String)> {
    let mut found: Vec<_> = site
        .targets()
        .filter_map(|candidate| match candidate.target {
            KnownCallTargetRef::RepositoryFunction { file, scope } => Some((file, scope)),
            KnownCallTargetRef::ModuleExport {
                repository_target, ..
            } => repository_target,
            KnownCallTargetRef::Global { .. } => None,
        })
        .map(|(file, scope)| (file.to_path_buf(), scope.to_string()))
        .collect();
    found.sort();
    found
}

#[test]
fn non_root_path_attr_resolves_from_declaring_folder() {
    let root = fixture_dir("rust-path-attr");
    let parser = rel(&root, "src/parser.rs");
    let parser_tests = rel(&root, "src/parser_tests.rs");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );

    assert!(
        has_call_edge(&graph, &parser_tests, "runs_helper", &parser, "helper"),
        "expected edge from runs_helper to helper"
    );
    let sites = sites_in_caller(&graph, &parser_tests, "runs_helper");
    let site = sites
        .iter()
        .find(|site| site.source_callee == "helper")
        .expect("helper call site");
    assert!(!site.has_unknown_target());
}

#[test]
fn inline_mod_path_attr_in_non_root_file_keeps_working() {
    let root = fixture_dir("rust-path-attr");
    let parser = rel(&root, "src/parser.rs");
    let inline_tests = rel(&root, "src/parser/inner/inline_tests.rs");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );

    assert!(
        has_call_edge(
            &graph,
            &inline_tests,
            "runs_inner_helper",
            &parser,
            "inner::inner_helper",
        ),
        "expected edge from runs_inner_helper to inner::inner_helper"
    );
}

#[test]
fn cfg_pair_keeps_both_module_files_as_candidates() {
    let root = fixture_dir("rust-path-attr");
    let service = rel(&root, "src/service.rs");
    let clock = rel(&root, "src/service/clock.rs");
    let fake_clock = rel(&root, "src/service/fake_clock.rs");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );

    assert!(!has_call_edge(&graph, &service, "tick", &clock, "now"));
    assert!(!has_call_edge(&graph, &service, "tick", &fake_clock, "now"));
    let sites = sites_in_caller(&graph, &service, "tick");
    let site = sites
        .iter()
        .find(|site| site.source_callee == "clock::now")
        .expect("clock::now call site");
    assert!(site.has_unknown_target());
    let mut expected = vec![(clock, "now".to_string()), (fake_clock, "now".to_string())];
    expected.sort();
    assert_eq!(functions(site), expected);
    assert_eq!(site.target_nodes().count(), 2);
}

#[test]
fn cfg_pair_with_one_defining_file_keeps_candidate_without_proven_edge() {
    let root = fixture_dir("rust-path-attr");
    let service = rel(&root, "src/service.rs");
    let meter = rel(&root, "src/service/meter.rs");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );

    assert!(!has_call_edge(
        &graph, &service, "measure", &meter, "record"
    ));
    let sites = sites_in_caller(&graph, &service, "measure");
    let site = sites
        .iter()
        .find(|site| site.source_callee == "meter::record")
        .expect("meter::record call site");
    assert!(site.has_unknown_target());
    assert_eq!(functions(site), vec![(meter, "record".to_string())]);
    assert_eq!(site.target_nodes().count(), 1);
}

#[test]
fn glob_over_cfg_module_pair_keeps_both_candidates() {
    let root = fixture_dir("rust-path-attr");
    let service = rel(&root, "src/service.rs");
    let service_caller = rel(&root, "src/service_caller.rs");
    let clock = rel(&root, "src/service/clock.rs");
    let fake_clock = rel(&root, "src/service/fake_clock.rs");
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );

    let mut expected = vec![
        (clock.clone(), "now".to_string()),
        (fake_clock.clone(), "now".to_string()),
    ];
    expected.sort();

    for (caller_file, caller, callee) in [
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
        let site = sites_in_caller(&graph, caller_file, caller)
            .into_iter()
            .find(|site| site.source_callee == callee)
            .unwrap_or_else(|| panic!("{callee} call site in {caller}"));
        assert!(site.has_unknown_target(), "{caller} should stay unknown");
        assert_eq!(functions(site), expected, "{caller} candidates");
        assert_eq!(site.target_nodes().count(), 2, "{caller} candidate nodes");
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
    let graph = build_native_graph(
        &root,
        GraphBuildPlan {
            native_calls: true,
            ..Default::default()
        },
    );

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
