use super::*;
use crate::codebase::ts_resolver::TsConfig;
use std::path::{Path, PathBuf};

mod csharp;
mod rust;
mod swift;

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
}
