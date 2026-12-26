use super::rust_test_helpers::{call_site, candidate_functions, native_plan};
use super::{build_native_graph, fixture_dir, has_call_edge, rel};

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
    assert!(!call_site(
        &graph,
        &file,
        "resolves_outer_past_private_cfg_pair",
        "pulse"
    )
    .has_unknown_target());

    let parent = call_site(&graph, &file, "hidden_pair::tests::calls_parent", "pulse");
    assert!(parent.has_unknown_target());
    assert_eq!(
        candidate_functions(parent),
        vec![(file.clone(), "hidden_pair::pulse".to_string())]
    );

    assert!(!has_call_edge(
        &graph,
        &file,
        "blocked_by_public_cfg_pair",
        &file,
        "public_fallback::pulse"
    ));
    let blocked = call_site(&graph, &file, "blocked_by_public_cfg_pair", "pulse");
    assert!(blocked.has_unknown_target());
    assert!(candidate_functions(blocked).contains(&(file, "visible_pair::pulse".to_string())));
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
    assert!(
        !call_site(&graph, &file, "enum_glob_through_fn_self_import", "ping").has_unknown_target()
    );

    assert!(has_call_edge(
        &graph,
        &file,
        "mod_glob_through_fn_self_import",
        &codec,
        "helpers::encode"
    ));
    assert!(
        !call_site(&graph, &file, "mod_glob_through_fn_self_import", "encode").has_unknown_target()
    );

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
    assert!(!call_site(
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
    assert!(!call_site(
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
    let diff = call_site(&graph, &file, "calls_diverging_cfg_pair", "alt_diff::chime");
    assert!(diff.has_unknown_target());
    let mut expected = vec![
        (leaf.clone(), "chime".to_string()),
        (alt_diff_b, "chime".to_string()),
    ];
    expected.sort();
    assert_eq!(candidate_functions(diff), expected);

    assert!(has_call_edge(
        &graph,
        &file,
        "read_reexported_child_glob",
        &leaf,
        "sub::chime"
    ));
    assert!(!call_site(&graph, &file, "read_reexported_child_glob", "chime").has_unknown_target());

    assert!(has_call_edge(
        &graph,
        &file,
        "calls_cyclic_glob_reexport",
        &file,
        "cyc_d::cyc_ok"
    ));
    assert!(has_call_edge(
        &graph,
        &file,
        "calls_cyclic_glob_reexport",
        &file,
        "cyc_d::sub_cyc::sub_ok"
    ));
}
