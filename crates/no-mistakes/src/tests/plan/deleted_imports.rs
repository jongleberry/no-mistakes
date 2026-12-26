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
    let deleted = &prepared.collected.deleted;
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
    use no_mistakes::codebase::dependencies::graph::{EdgeKind, NodeId};
    for path in deleted {
        // A deleted mock has a resource edge but no literal import of its path.
        let manual = path
            .parent()
            .and_then(std::path::Path::file_name)
            .is_some_and(|dir| dir == "__mocks__");
        if !include_setup_edges && !manual {
            continue;
        }
        let Some(neighbors) = graph.dependents_of_node(&NodeId::file(path)) else {
            continue;
        };
        let relative = relative_path(&prepared.root, path);
        for (neighbor, kind) in neighbors {
            let NodeId::File(neighbor_path) = neighbor else {
                continue;
            };
            if (include_setup_edges && matches!(kind, EdgeKind::VitestSetup(_)))
                || (manual && *kind == EdgeKind::Resource)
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
    let mut tests: Vec<_> = selected
        .into_iter()
        .filter(|(path, _)| catalog.is_none_or(|files| files.contains(path)))
        .map(|(_, test)| test)
        .collect();
    tests.sort_by(|a, b| a.test_file.cmp(&b.test_file));
    Ok(tests)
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
