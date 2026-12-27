use super::super::call_val;
use super::{caller_files, dead_row, dead_val, impact_val};
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &format!("../../fixtures/symbols/{name}"),
    )
}

#[test]
fn rust_queries_do_not_invent_std_generic_or_unrelated_callers() {
    let root = fixture("rust-invented-callers");

    let error_impact = impact_val(&root, "src/faults.rs", "Error");
    assert_eq!(
        caller_files(&error_impact["productionCallers"]),
        vec!["src/consumer.rs", "src/lib.rs"]
    );
    let error_calls = call_val(&root, "src/faults.rs", "Error");
    assert_eq!(
        caller_files(&error_calls["callSites"]),
        vec!["src/consumer.rs", "src/lib.rs"]
    );

    let b_impact = impact_val(&root, "src/codec.rs", "B");
    assert_eq!(
        caller_files(&b_impact["productionCallers"]),
        vec!["src/consumer.rs"]
    );
    let b_calls = call_val(&root, "src/codec.rs", "B");
    assert_eq!(caller_files(&b_calls["callSites"]), vec!["src/consumer.rs"]);

    let quote_impact = impact_val(&root, "src/codec.rs", "quote");
    assert_eq!(
        caller_files(&quote_impact["productionCallers"]),
        vec![
            "src/consumer.rs",
            "src/nested_macro_caller.rs",
            "src/nested_shadowed_caller.rs",
            "src/shadowed_macro_caller.rs",
            "src/std_fmt_caller.rs",
        ]
    );

    let new_impact = impact_val(&root, "src/badge.rs", "new");
    assert_eq!(
        caller_files(&new_impact["productionCallers"]),
        vec![
            "src/consumer.rs",
            "src/handle_caller.rs",
            "src/split_impl.rs"
        ]
    );
    let new_calls = call_val(&root, "src/badge.rs", "new");
    assert_eq!(
        caller_files(&new_calls["callSites"]),
        vec![
            "src/consumer.rs",
            "src/handle_caller.rs",
            "src/split_impl.rs"
        ]
    );

    let dead = dead_val(&root, "src/badge.rs", &["new"]);
    assert_eq!(dead_row(&dead, "new")["importerCount"], 3);

    let label_impact = impact_val(&root, "src/badge.rs", "label");
    assert_eq!(
        caller_files(&label_impact["productionCallers"]),
        vec!["src/consumer.rs"]
    );

    let internal_new_calls = call_val(&root, "src/badge.rs", "internal_new");
    assert_eq!(
        caller_files(&internal_new_calls["callSites"]),
        vec![
            "src/alias_caller.rs",
            "src/block_caller.rs",
            "src/consumer.rs",
            "src/handle_caller.rs",
            "src/qualified_internal_caller.rs",
            "src/split_impl.rs"
        ]
    );

    let impact = impact_val(&root, "src/badge.rs", "internal_new");
    assert_eq!(
        caller_files(&impact["productionCallers"]),
        caller_files(&internal_new_calls["callSites"])
    );

    let other_new_calls = call_val(&root, "src/other_badge.rs", "internal_new");
    assert!(
        caller_files(&other_new_calls["callSites"]).is_empty(),
        "shadowing import inside method must not redirect Self::internal_new() to other_badge::Badge"
    );
    let other_new_impact = impact_val(&root, "src/other_badge.rs", "internal_new");
    assert!(
        caller_files(&other_new_impact["productionCallers"]).is_empty(),
        "shadowing import inside method must not redirect Self::internal_new() impact to other_badge::Badge"
    );
}

#[test]
fn rust_call_sites_follows_renamed_reexport_chains() {
    let root = fixture("rust-reexport-call-sites");

    let calls = call_val(&root, "src/codec.rs", "decode");
    let call_files = caller_files(&calls["callSites"]);
    assert_eq!(
        call_files,
        vec![
            "src/caller.rs",
            "src/lib.rs",
            "src/local_caller.rs",
            "src/relay.rs"
        ]
    );
    assert!(!call_files.contains(&"src/unrelated_caller.rs"));

    let impact = impact_val(&root, "src/codec.rs", "decode");
    let mut impact_files = caller_files(&impact["productionCallers"]);
    impact_files.sort_unstable();
    assert_eq!(impact_files, call_files);
}
