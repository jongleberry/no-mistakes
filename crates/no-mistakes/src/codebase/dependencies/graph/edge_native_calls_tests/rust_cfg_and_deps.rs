use super::super::{GraphBuildPlan, KnownCallTargetRef, ResolvedCallSite, ResolvedCallTarget};
use super::{build_native_graph, fixture_dir, has_call_edge, rel, sites_in_caller};
use std::path::PathBuf;

fn native_plan() -> GraphBuildPlan {
    GraphBuildPlan {
        native_calls: true,
        ..Default::default()
    }
}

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

fn site<'a>(
    graph: &'a super::super::DepGraph,
    file: &PathBuf,
    caller: &str,
    callee: &str,
) -> &'a ResolvedCallSite {
    sites_in_caller(graph, file, caller)
        .into_iter()
        .find(|s| s.source_callee == callee)
        .unwrap_or_else(|| panic!("no call of `{callee}` in `{caller}`"))
}

#[test]
fn cargo_deps_scope_workspace_crate_heads_to_declared_dependencies() {
    let root = fixture_dir("rust-cfg-and-deps");
    let cargo_deps = rel(&root, "crates/consumer/src/cargo_deps.rs");
    let main_rs = rel(&root, "crates/consumer/src/main.rs");
    let consumer_lib = rel(&root, "crates/consumer/src/lib.rs");
    let ledger = rel(&root, "crates/ledger/src/lib.rs");
    let wire_http = rel(&root, "crates/wire_http/src/lib.rs");
    let clock_unix = rel(&root, "crates/clock_unix/src/lib.rs");
    let clock_other = rel(&root, "crates/clock_other/src/lib.rs");
    let graph = build_native_graph(&root, native_plan());

    assert!(!has_call_edge(
        &graph,
        &cargo_deps,
        "calls_registry_http",
        &wire_http,
        "Request::new"
    ));
    let reg = site(
        &graph,
        &cargo_deps,
        "calls_registry_http",
        "wire_http::Request::new",
    );
    assert!(matches!(
        &reg.target,
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: None, .. }
            if specifier == "wire_http" && export_path == "Request::new"
    ));

    assert!(!has_call_edge(
        &graph,
        &cargo_deps,
        "calls_workspace_registry_http",
        &wire_http,
        "Request::new"
    ));
    let ws_reg = site(
        &graph,
        &cargo_deps,
        "calls_workspace_registry_http",
        "ws_http::Request::new",
    );
    assert!(matches!(
        &ws_reg.target,
        ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: None, .. }
            if specifier == "wire_http" && export_path == "Request::new"
    ));

    assert!(!has_call_edge(
        &graph,
        &cargo_deps,
        "calls_unrenamed_ledger",
        &ledger,
        "record"
    ));
    let unrenamed = site(
        &graph,
        &cargo_deps,
        "calls_unrenamed_ledger",
        "ledger::record",
    );
    assert_eq!(unrenamed.target, ResolvedCallTarget::Unknown);

    assert!(!has_call_edge(
        &graph,
        &cargo_deps,
        "calls_cfg_target_dep",
        &clock_unix,
        "tick"
    ));
    assert!(!has_call_edge(
        &graph,
        &cargo_deps,
        "calls_cfg_target_dep",
        &clock_other,
        "tick"
    ));
    let cfg_dep = site(
        &graph,
        &cargo_deps,
        "calls_cfg_target_dep",
        "clock_dep::tick",
    );
    assert!(cfg_dep.has_unknown_target());
    let mut expected_ticks = vec![
        (clock_unix, "tick".to_string()),
        (clock_other, "tick".to_string()),
    ];
    expected_ticks.sort();
    assert_eq!(functions(cfg_dep), expected_ticks);

    assert!(has_call_edge(
        &graph,
        &cargo_deps,
        "calls_renamed_local_ledger",
        &ledger,
        "record"
    ));
    assert!(has_call_edge(
        &graph,
        &cargo_deps,
        "calls_workspace_local_ledger",
        &ledger,
        "record"
    ));
    assert!(has_call_edge(
        &graph,
        &cargo_deps,
        "calls_glob_renamed_local_ledger",
        &ledger,
        "record"
    ));

    assert!(!has_call_edge(
        &graph,
        &cargo_deps,
        "calls_glob_registry_http",
        &wire_http,
        "Request::new"
    ));
    let glob_reg = site(
        &graph,
        &cargo_deps,
        "calls_glob_registry_http",
        "Request::new",
    );
    assert_eq!(glob_reg.target, ResolvedCallTarget::Unknown);

    let alias_lib = rel(&root, "crates/alias_lib/src/lib.rs");
    let patched_svc = rel(&root, "crates/patched_svc/src/lib.rs");
    for caller in [
        "calls_unrenamed_custom_lib_name",
        "calls_renamed_custom_lib_name",
    ] {
        assert!(has_call_edge(
            &graph,
            &cargo_deps,
            caller,
            &alias_lib,
            "ping_api"
        ));
    }
    assert!(!has_call_edge(
        &graph,
        &cargo_deps,
        "calls_pkg_name_not_exposed",
        &alias_lib,
        "ping_api"
    ));
    let pkg_name_call = site(
        &graph,
        &cargo_deps,
        "calls_pkg_name_not_exposed",
        "alias_lib_pkg::ping_api",
    );
    assert_eq!(pkg_name_call.target, ResolvedCallTarget::Unknown);

    assert!(!has_call_edge(
        &graph,
        &cargo_deps,
        "calls_patched_registry_dep",
        &patched_svc,
        "run"
    ));
    let patched = site(
        &graph,
        &cargo_deps,
        "calls_patched_registry_dep",
        "patched_svc::run",
    );
    assert!(patched.has_unknown_target());
    assert_eq!(functions(patched), vec![(patched_svc, "run".to_string())]);

    assert!(has_call_edge(
        &graph,
        &main_rs,
        "main",
        &consumer_lib,
        "local_entry"
    ));
}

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

    for (caller, callee) in [("read_time", "sys::now"), ("read_via_glob", "now")] {
        assert!(!has_call_edge(&graph, &file, caller, &unix_impl, "now"));
        assert!(!has_call_edge(&graph, &file, caller, &other_impl, "now"));
        let call = site(&graph, &file, caller, callee);
        assert!(call.has_unknown_target(), "{caller} should stay unknown");
        assert_eq!(functions(call), both, "{caller} candidates");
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
    let mixed = site(&graph, &file, "read_mixed", "mixed_sys::now");
    assert!(mixed.has_unknown_target());
    let mut expected_mixed = vec![
        (file.clone(), "mixed_sys::now".to_string()),
        (other_impl, "now".to_string()),
    ];
    expected_mixed.sort();
    assert_eq!(functions(mixed), expected_mixed);

    assert!(has_call_edge(
        &graph,
        &file,
        "read_steady",
        &shared_impl,
        "steady"
    ));
    let steady = site(&graph, &file, "read_steady", "shared_sys::steady");
    assert!(!steady.has_unknown_target());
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
    let call = site(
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
    assert_eq!(functions(call), expected);

    assert!(has_call_edge(
        &graph,
        &file,
        "calls_crate_root_without_import",
        &router_lib,
        "dispatch"
    ));
    let root_call = site(
        &graph,
        &file,
        "calls_crate_root_without_import",
        "router::dispatch",
    );
    assert!(!root_call.has_unknown_target());
}

#[test]
fn private_cfg_duplicates_do_not_hide_outer_glob() {
    let root = fixture_dir("rust-cfg-and-deps");
    let file = rel(&root, "crates/consumer/src/private_cfg_glob.rs");
    let graph = build_native_graph(&root, native_plan());

    assert!(has_call_edge(
        &graph,
        &file,
        "resolves_outer_past_private_cfg_pair",
        &file,
        "public_fallback::pulse"
    ));
    let passed = site(
        &graph,
        &file,
        "resolves_outer_past_private_cfg_pair",
        "pulse",
    );
    assert!(!passed.has_unknown_target());

    let parent_call = site(&graph, &file, "hidden_pair::tests::calls_parent", "pulse");
    assert!(parent_call.has_unknown_target());
    assert_eq!(
        functions(parent_call),
        vec![(file.clone(), "hidden_pair::pulse".to_string())]
    );

    assert!(!has_call_edge(
        &graph,
        &file,
        "blocked_by_public_cfg_pair",
        &file,
        "public_fallback::pulse"
    ));
    let blocked = site(&graph, &file, "blocked_by_public_cfg_pair", "pulse");
    assert!(blocked.has_unknown_target());
    assert!(functions(blocked).contains(&(file, "visible_pair::pulse".to_string())));
}

#[test]
fn type_and_glob_paths_skip_non_module_self_named_import() {
    let root = fixture_dir("rust-cfg-and-deps");
    let file = rel(&root, "crates/consumer/src/type_self_import.rs");
    let fallback = rel(&root, "crates/consumer/src/fallback.rs");
    let codec = rel(&root, "crates/codec/src/lib.rs");
    let nested_mod = rel(&root, "crates/nested_mod/src/lib.rs");
    let graph = build_native_graph(&root, native_plan());

    assert!(has_call_edge(
        &graph,
        &file,
        "enum_glob_through_fn_self_import",
        &fallback,
        "ping"
    ));
    assert!(!site(&graph, &file, "enum_glob_through_fn_self_import", "ping").has_unknown_target());

    assert!(has_call_edge(
        &graph,
        &file,
        "mod_glob_through_fn_self_import",
        &codec,
        "helpers::encode"
    ));
    assert!(!site(&graph, &file, "mod_glob_through_fn_self_import", "encode").has_unknown_target());

    assert!(has_call_edge(
        &graph,
        &file,
        "mod_glob_through_mod_self_import",
        &nested_mod,
        "nested_mod::helpers::encode"
    ));
    assert!(!has_call_edge(
        &graph,
        &file,
        "mod_glob_through_mod_self_import",
        &nested_mod,
        "helpers::encode"
    ));
}

#[test]
fn cfg_alternatives_do_not_share_glob_read_set() {
    let root = fixture_dir("rust-cfg-and-deps");
    let file = rel(&root, "crates/consumer/src/shared_glob_cfg.rs");
    let leaf = rel(&root, "crates/consumer/src/shared_glob_cfg/leaf.rs");
    let alt_diff_b = rel(&root, "crates/consumer/src/shared_glob_cfg/alt_diff_b.rs");
    let graph = build_native_graph(&root, native_plan());

    assert!(has_call_edge(
        &graph,
        &file,
        "calls_through_shared_nested_glob",
        &leaf,
        "chime"
    ));
    assert!(!site(
        &graph,
        &file,
        "calls_through_shared_nested_glob",
        "alt::chime"
    )
    .has_unknown_target());

    assert!(has_call_edge(
        &graph,
        &file,
        "calls_sub_glob_through_shared_nested_glob",
        &leaf,
        "sub::chime"
    ));
    assert!(!site(
        &graph,
        &file,
        "calls_sub_glob_through_shared_nested_glob",
        "chime"
    )
    .has_unknown_target());

    assert!(!has_call_edge(
        &graph,
        &file,
        "calls_diverging_cfg_pair",
        &leaf,
        "chime"
    ));
    assert!(!has_call_edge(
        &graph,
        &file,
        "calls_diverging_cfg_pair",
        &alt_diff_b,
        "chime"
    ));
    let diff = site(&graph, &file, "calls_diverging_cfg_pair", "alt_diff::chime");
    assert!(diff.has_unknown_target());
    let mut expected = vec![
        (leaf.clone(), "chime".to_string()),
        (alt_diff_b, "chime".to_string()),
    ];
    expected.sort();
    assert_eq!(functions(diff), expected);

    assert!(has_call_edge(
        &graph,
        &file,
        "read_reexported_child_glob",
        &leaf,
        "sub::chime"
    ));
    assert!(!site(&graph, &file, "read_reexported_child_glob", "chime").has_unknown_target());
}
