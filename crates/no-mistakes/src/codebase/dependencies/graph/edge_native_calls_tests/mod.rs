use super::*;
use crate::codebase::ts_resolver::TsConfig;
use std::path::{Path, PathBuf};

mod ambiguity;
mod call_parity;
mod csharp;
mod csharp_dispatch;
mod csharp_overloads;
mod demand;
mod local_fn_syntax_gaps;
mod rust;
mod rust_call_scopes;
mod rust_cargo_deps;
mod rust_cfg_globs;
mod rust_cfg_inline_and_self;
mod rust_generic_calls;
mod rust_path_attr;
mod rust_path_attr_globs;
mod rust_test_helpers;
mod rust_resolution_glob_unknowns;
mod rust_resolution_globs;
mod rust_resolution_paths;
mod rust_resolution_trait_enum_globs;
mod rust_targets;
mod rust_visibility;
mod shadowing;
mod signature_syntax_gaps;
mod swift;
mod swift_dispatch;
mod swift_local_fns;
mod swift_review;
mod swift_targets;

pub(super) fn rel(root: &Path, path: &str) -> PathBuf {
    no_mistakes_invocation::RepoPath::resolve_os_path(root, path)
}

pub(super) fn fixture_dir(sub: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(&rel(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &format!("fixtures/native-invocation-identities/{sub}"),
    ))
}

pub(super) fn build_native_graph(root: &Path, plan: GraphBuildPlan) -> DepGraph {
    let files = crate::codebase::ts_source::discover_visible_paths(root);
    let graph_files = GraphFiles::from_files(files);
    DepGraph::build_with_plan_files_config_and_facts(
        root,
        &TsConfig::default(),
        plan,
        &graph_files,
        None,
        None,
    )
    .expect("native graph build")
}

pub(super) fn sites_in_caller<'a>(
    graph: &'a DepGraph,
    file: &Path,
    caller: &str,
) -> Vec<&'a ResolvedCallSite> {
    graph
        .call_sites_in_file(file)
        .iter()
        .filter(|s| s.caller.as_deref() == Some(caller))
        .collect()
}

pub(super) fn has_call_edge(
    graph: &DepGraph,
    from_file: &Path,
    from_sym: &str,
    to_file: &Path,
    to_sym: &str,
) -> bool {
    let from = NodeId::symbol(from_file, from_sym);
    let to = NodeId::symbol(to_file, to_sym);
    graph
        .dependencies_of_node(&from)
        .is_some_and(|deps| deps.iter().any(|(n, k)| n == &to && *k == EdgeKind::Call))
}

#[test]
fn native_call_plan_merges_traversal_widening() {
    let mut plan = GraphBuildPlan {
        native_calls: true,
        native_call_traversal: Some(CallTraversal::File),
        ..Default::default()
    };
    plan.include(GraphBuildPlan {
        native_calls: true,
        native_call_traversal: Some(CallTraversal::File),
        ..Default::default()
    });
    assert_eq!(plan.native_call_traversal, Some(CallTraversal::File));
    plan.include(GraphBuildPlan {
        native_calls: true,
        native_call_traversal: Some(CallTraversal::Direct),
        ..Default::default()
    });
    assert_eq!(plan.native_call_traversal, Some(CallTraversal::Direct));
    plan.include(GraphBuildPlan {
        native_calls: true,
        native_call_traversal: Some(CallTraversal::Transitive),
        ..Default::default()
    });
    assert_eq!(plan.native_call_traversal, Some(CallTraversal::Transitive));

    // Enabled default (None -> Direct) merged with File must pick Direct in both orders.
    let default_plan = GraphBuildPlan {
        native_calls: true,
        native_call_traversal: None,
        ..Default::default()
    };
    let file_plan = GraphBuildPlan {
        native_calls: true,
        native_call_traversal: Some(CallTraversal::File),
        ..Default::default()
    };
    let mut default_then_file = default_plan;
    default_then_file.include(file_plan);
    assert_eq!(default_then_file.native_call_traversal, Some(CallTraversal::Direct));

    let mut file_then_default = file_plan;
    file_then_default.include(default_plan);
    assert_eq!(file_then_default.native_call_traversal, Some(CallTraversal::Direct));

    // Disabled plans stay neutral even when merging with File.
    let disabled = GraphBuildPlan::default();
    let mut disabled_then_file = disabled;
    disabled_then_file.include(file_plan);
    assert_eq!(disabled_then_file.native_call_traversal, Some(CallTraversal::File));
    let mut file_then_disabled = file_plan;
    file_then_disabled.include(disabled);
    assert_eq!(file_then_disabled.native_call_traversal, Some(CallTraversal::File));

    // Saved-fixture verification: merged default+File keeps cross-file edges.
    let root = fixture_dir("rust");
    let lib = rel(&root, "crates/app/src/lib.rs");
    let risky = rel(&root, "crates/app/src/risky_api.rs");
    let merged_graph = build_native_graph(&root, default_then_file);
    assert!(has_call_edge(&merged_graph, &lib, "same_name_and_aliases", &risky, "run"));
}

#[test]
fn native_syntax_gap_relevance_matches_file_range_and_ancestor_scopes() {
    let file_gap = NativeSyntaxGap {
        start_byte: 10,
        end_byte: 20,
        start_line: 2,
        end_line: 2,
        enclosing_scope: None,
        affects_file_scope: true,
        message: "broken import".to_string(),
    };
    assert!(file_gap.is_relevant_to(Some("healthy"), 100));

    let range_gap = NativeSyntaxGap {
        start_byte: 50,
        end_byte: 80,
        start_line: 5,
        end_line: 6,
        enclosing_scope: Some("Outer".to_string()),
        affects_file_scope: false,
        message: "error".to_string(),
    };
    assert!(range_gap.is_relevant_to(Some("Other"), 60));
    assert!(range_gap.is_relevant_to(Some("Outer::inner"), 100));
    assert!(range_gap.is_relevant_to(Some("Outer.inner"), 100));
    assert!(!range_gap.is_relevant_to(Some("Outer#2"), 100));
    assert!(!range_gap.is_relevant_to(Some("OuterSibling"), 100));
    assert!(!range_gap.is_relevant_to(None, 100));

    let root_gap = NativeSyntaxGap {
        enclosing_scope: None,
        ..range_gap
    };
    assert!(root_gap.is_relevant_to(Some("Any"), 200));
}
