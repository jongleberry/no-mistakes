use no_mistakes_core::codebase::dependencies::graph::{unread_markdown_pages, DepGraph, NodeId};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::tests::plan::{
    impact_reason_label, path_confidence, relative_path, slash_node_name, PathParents,
    ReachableTestPaths,
};
use no_mistakes_core::tests::{
    via_details_from_edges, ImpactReason, SelectedTest, TestPlan, Warning,
};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub const WARNING_TYPE: &str = "unreadable-markdown";

/// A page that something depends on and whose own links are unknown.
pub type UnreadPage = (PathBuf, String);

/// Pages that nothing depends on cannot lead to a test, so they stay out.
pub fn unread_pages_with_dependents(
    files: &[PathBuf],
    sources: &SourceStore,
    graph: &DepGraph,
) -> Vec<UnreadPage> {
    unread_markdown_pages(
        files
            .iter()
            .map(PathBuf::as_path)
            .filter(|path| graph.dependents_of_node(&NodeId::file(*path)).is_some()),
        sources,
    )
}

/// Any changed file may be a link target of an unread page, so every test
/// behind the page belongs in the plan. The reason names the page and not the
/// changed file: no link between the two is known.
pub fn unread_page_tests(
    root: &Path,
    pages: &[UnreadPage],
    search: impl Fn(&NodeId) -> (ReachableTestPaths, PathParents),
) -> (Vec<SelectedTest>, Vec<Warning>) {
    let mut selected: BTreeMap<String, SelectedTest> = BTreeMap::new();
    let mut warnings = Vec::new();
    for (page, detail) in pages {
        let page_name = relative_path(root, page);
        let (reachable, parents) = search(&NodeId::file(page));
        if reachable.is_empty() {
            continue;
        }
        warnings.push(Warning {
            r#type: WARNING_TYPE.to_string(),
            message: format!("{detail}. The tests that depend on the page are selected."),
            file: page_name.clone(),
            line: None,
        });
        for (test, edges) in reachable {
            let mut path = vec![slash_node_name(&test, root)];
            let mut current = &test;
            while let Some((parent, _)) = parents.get(current) {
                path.push(slash_node_name(parent, root));
                current = parent;
            }
            path.reverse();
            let test_file = slash_node_name(&test, root);
            let confidence = path_confidence(&edges);
            let entry = selected
                .entry(test_file.clone())
                .or_insert_with(|| SelectedTest {
                    kind: None,
                    native_scope: Default::default(),
                    test_file,
                    confidence,
                    targets: Vec::new(),
                    reasons: Vec::new(),
                });
            entry.confidence = entry.confidence.max(confidence);
            entry.reasons.push(ImpactReason::new(
                page_name.clone(),
                path,
                edges
                    .iter()
                    .map(|edge| impact_reason_label(*edge).to_string())
                    .collect(),
                via_details_from_edges(&edges),
            ));
        }
    }
    (selected.into_values().collect(), warnings)
}

/// Pages that a plan names as the `changed_file` of a reason although nobody
/// changed them.
#[doc(hidden)]
pub fn unchanged_pages(plan: &TestPlan) -> HashSet<&str> {
    plan.warnings
        .iter()
        .filter(|warning| warning.r#type == WARNING_TYPE)
        .map(|warning| warning.file.as_str())
        .filter(|page| !plan.changed_files.iter().any(|changed| changed == page))
        .collect()
}
