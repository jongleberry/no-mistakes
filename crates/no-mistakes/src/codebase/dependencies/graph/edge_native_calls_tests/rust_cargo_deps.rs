use super::super::ResolvedCallTarget;
use super::rust_test_helpers::{call_site, candidate_functions, native_plan};
use super::{build_native_graph, fixture_dir, has_call_edge, rel};

#[test]
fn cargo_deps_scope_workspace_crate_heads_to_declared_dependencies() {
    let root = fixture_dir("rust-cfg-and-deps");
    let file = rel(&root, "crates/consumer/src/cargo_deps.rs");
    let main_rs = rel(&root, "crates/consumer/src/main.rs");
    let consumer_lib = rel(&root, "crates/consumer/src/lib.rs");
    let ledger = rel(&root, "crates/ledger/src/lib.rs");
    let wire_http = rel(&root, "crates/wire_http/src/lib.rs");
    let clock_unix = rel(&root, "crates/clock_unix/src/lib.rs");
    let clock_other = rel(&root, "crates/clock_other/src/lib.rs");
    let alias_lib = rel(&root, "crates/alias_lib/src/lib.rs");
    let patched_svc = rel(&root, "crates/patched_svc/src/lib.rs");
    let g = build_native_graph(&root, native_plan());

    for (caller, name) in [
        ("calls_registry_http", "wire_http::Request::new"),
        ("calls_workspace_registry_http", "ws_http::Request::new"),
    ] {
        assert!(!has_call_edge(
            &g,
            &file,
            caller,
            &wire_http,
            "Request::new"
        ));
        let hit = call_site(&g, &file, caller, name);
        assert!(matches!(
            &hit.target,
            ResolvedCallTarget::ModuleExport { specifier, export_path, repository_target: None, .. }
                if specifier.as_ref() == "wire_http" && export_path.as_ref() == "Request::new"
        ));
    }

    assert!(!has_call_edge(
        &g,
        &file,
        "calls_unrenamed_ledger",
        &ledger,
        "record"
    ));
    assert_eq!(
        call_site(&g, &file, "calls_unrenamed_ledger", "ledger::record").target,
        ResolvedCallTarget::Unknown
    );

    assert!(!has_call_edge(
        &g,
        &file,
        "calls_cfg_target_dep",
        &clock_unix,
        "tick"
    ));
    assert!(!has_call_edge(
        &g,
        &file,
        "calls_cfg_target_dep",
        &clock_other,
        "tick"
    ));
    let cfg_dep = call_site(&g, &file, "calls_cfg_target_dep", "clock_dep::tick");
    assert!(cfg_dep.has_unknown_target());
    let mut ticks = vec![
        (clock_unix, "tick".to_string()),
        (clock_other, "tick".to_string()),
    ];
    ticks.sort();
    assert_eq!(candidate_functions(cfg_dep), ticks);

    for caller in [
        "calls_renamed_local_ledger",
        "calls_workspace_local_ledger",
        "calls_glob_renamed_local_ledger",
    ] {
        assert!(has_call_edge(&g, &file, caller, &ledger, "record"));
    }
    assert!(!has_call_edge(
        &g,
        &file,
        "calls_glob_registry_http",
        &wire_http,
        "Request::new"
    ));
    assert_eq!(
        call_site(&g, &file, "calls_glob_registry_http", "Request::new").target,
        ResolvedCallTarget::Unknown
    );

    for caller in [
        "calls_unrenamed_custom_lib_name",
        "calls_renamed_custom_lib_name",
    ] {
        assert!(has_call_edge(&g, &file, caller, &alias_lib, "ping_api"));
    }
    assert!(!has_call_edge(
        &g,
        &file,
        "calls_pkg_name_not_exposed",
        &alias_lib,
        "ping_api"
    ));
    assert_eq!(
        call_site(
            &g,
            &file,
            "calls_pkg_name_not_exposed",
            "alias_lib_pkg::ping_api"
        )
        .target,
        ResolvedCallTarget::Unknown
    );

    assert!(!has_call_edge(
        &g,
        &file,
        "calls_patched_registry_dep",
        &patched_svc,
        "run"
    ));
    let patched = call_site(&g, &file, "calls_patched_registry_dep", "patched_svc::run");
    assert!(patched.has_unknown_target());
    assert_eq!(
        candidate_functions(patched),
        vec![(patched_svc, "run".to_string())]
    );
    assert!(has_call_edge(
        &g,
        &file,
        "calls_glob_fn_named_like_external_dep",
        &file,
        "shadow_http::wire_http"
    ));
    assert!(has_call_edge(
        &g,
        &file,
        "calls_glob_mod_named_like_external_dep",
        &file,
        "shadow_http_mod::wire_http::run"
    ));
    assert!(has_call_edge(
        &g,
        &file,
        "calls_glob_mod_type_path_named_like_external_dep",
        &file,
        "shadow_http_mod::wire_http::sub::run_sub"
    ));
    assert!(!has_call_edge(
        &g,
        &file,
        "calls_local_dep_beside_external_glob",
        &ledger,
        "record"
    ));
    let beside_ext = call_site(
        &g,
        &file,
        "calls_local_dep_beside_external_glob",
        "bookkeeping::record",
    );
    assert!(beside_ext.has_unknown_target());
    assert_eq!(
        candidate_functions(beside_ext),
        vec![(ledger, "record".to_string())]
    );
    assert!(has_call_edge(
        &g,
        &main_rs,
        "main",
        &consumer_lib,
        "local_entry"
    ));
}

#[test]
fn overrides_keep_declared_paths_as_candidates() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &rel(std::path::Path::new(env!("CARGO_MANIFEST_DIR")), "../../test-cases/codebase-analysis/review-241/fixture"),
    );
    let graph = build_native_graph(&root, native_plan());
    let caller = rel(&root, "app/src/lib.rs");
    let target = rel(&root, "lib/src/lib.rs");
    let hit = call_site(&graph, &caller, "entry", "lib::work");
    assert!(hit.has_unknown_target());
    assert_eq!(candidate_functions(hit), [(target.clone(), "work".into())]);
    assert!(!has_call_edge(&graph, &caller, "entry", &target, "work"));
}
