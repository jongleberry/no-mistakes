use super::{
    relative_path, trace_deleted_importer, HashMap, HashSet, PathBuf, Result, SelectedTest,
};
use crate::tests::prepared_plan::PreparedTestPlanRequest;

/// Missing targets have no live edge. Start at their eligible importers and
/// retain the deleted file as the first step of each selection reason.
pub(in crate::tests) fn deleted_import_tests(
    prepared: &PreparedTestPlanRequest,
    catalog: Option<&HashSet<PathBuf>>,
    include_setup_edges: bool,
) -> Result<Vec<SelectedTest>> {
    let deleted = import_deletions(prepared);
    if deleted.is_empty() {
        return Ok(Vec::new());
    }
    let mut selected = HashMap::new();
    let graph = prepared.graph()?;
    for (path, importers) in prepared.deleted_import_dependents(deleted.iter().cloned())? {
        let relative = relative_path(&prepared.root, &path);
        for importer in importers {
            trace_deleted_importer(
                &importer,
                &relative,
                graph,
                prepared.test_filter(),
                &prepared.root,
                &mut selected,
            );
        }
    }
    // Unconfigured plans already walk every deleted node. Runner plans need
    // phantom resource edges too, even when setup recovery is disabled.
    if catalog.is_some() {
        use no_mistakes::codebase::dependencies::graph::{EdgeKind, NodeId};
        for path in &deleted {
            let relative = relative_path(&prepared.root, path);
            if let Some(neighbors) = graph.dependents_of_node(&NodeId::file(path)) {
                for (neighbor, kind) in neighbors {
                    if let (NodeId::File(neighbor_path), EdgeKind::Resource, _)
                    | (NodeId::File(neighbor_path), EdgeKind::VitestSetup(_), true) =
                        (neighbor, kind, include_setup_edges)
                    {
                        trace_deleted_importer(
                            neighbor_path,
                            &relative,
                            graph,
                            prepared.test_filter(),
                            &prepared.root,
                            &mut selected,
                        );
                    }
                }
            }
        }
    }
    let mut tests: Vec<_> = selected
        .into_iter()
        .filter(|(path, _)| catalog.is_none_or(|files| files.contains(path)))
        .map(|(_, test)| test)
        .collect();
    tests.sort_by(|a, b| a.test_file.cmp(&b.test_file));
    Ok(tests)
}

/// Explicit paths have no diff status. The prepared request already separated
/// live files and warned about missing paths unknown to Git. Reuse both facts
/// without assigning Git diff provenance to the caller's input.
fn import_deletions(prepared: &PreparedTestPlanRequest) -> Vec<PathBuf> {
    let collected = &prepared.collected;
    let mut deleted = collected.deleted.clone();
    if collected.manual_files.is_empty() || collected.files.len() == prepared.changed_files.len() {
        return deleted;
    }
    let live: HashSet<_> = prepared.changed_files.iter().collect();
    let unknown: HashSet<_> = collected
        .unknown_files
        .iter()
        .map(|w| w.file.as_str())
        .collect();
    for path in &collected.manual_files {
        if !live.contains(path) && !unknown.contains(relative_path(&prepared.root, path).as_str()) {
            deleted.push(path.clone());
        }
    }
    deleted
}

pub(in crate::tests) fn configured_deleted_imports(
    prepared: &PreparedTestPlanRequest,
    framework: crate::tests::TestFramework,
    catalog: &HashSet<PathBuf>,
) -> Result<Vec<SelectedTest>> {
    if !crate::tests::prepared_plan::javascript_dependency_framework(Some(framework)) {
        return Ok(Vec::new());
    }
    deleted_import_tests(
        prepared,
        Some(catalog),
        framework == crate::tests::TestFramework::Bun,
    )
}

pub(in crate::tests) fn deleted_group_candidates(
    deleted: &[SelectedTest],
    group: no_mistakes::config::v2::schema::TestPlanGroupType,
) -> Vec<SelectedTest> {
    use no_mistakes::config::v2::schema::TestPlanGroupType;
    // A direct reason contains only the deleted file and the importing test.
    deleted
        .iter()
        .filter(|test| match group {
            TestPlanGroupType::Direct => test.reasons.iter().any(|reason| reason.path.len() == 2),
            TestPlanGroupType::Dependencies => true,
            _ => false,
        })
        .cloned()
        .collect()
}
