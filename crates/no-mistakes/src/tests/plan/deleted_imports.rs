use super::{
    relative_path, trace_deleted_importer, HashMap, HashSet, PathBuf, Result, SelectedTest,
};
use crate::tests::prepared_plan::PreparedTestPlanRequest;

/// Missing targets have no live edge. Start at their eligible importers and
/// retain the deleted file as the first step of each selection reason.
pub(in crate::tests) fn deleted_import_tests(
    prepared: &PreparedTestPlanRequest,
    catalog: Option<&HashSet<PathBuf>>,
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
    let mut tests: Vec<_> = selected
        .into_iter()
        .filter(|(path, _)| catalog.is_none_or(|files| files.contains(path)))
        .map(|(_, test)| test)
        .collect();
    tests.sort_by(|a, b| a.test_file.cmp(&b.test_file));
    Ok(tests)
}
