// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::*;
use crate::tests::{configured_plan, configured_plan_candidates, prepared_plan, TestFramework};

/// Apply Vitest's conservative setup handling after ordinary union tracing so
/// exact graph candidates retain their established priority.
pub(super) fn apply_union_fallback(
    prepared: &prepared_plan::PreparedTestPlanRequest,
    changed_files: &[PathBuf],
    deleted_files: &[PathBuf],
    include_glob: &GlobMatcher,
    selected_map: &mut HashMap<PathBuf, SelectedTest>,
    warnings: &mut Vec<Warning>,
    warnings_seen: &mut HashSet<WarningKey>,
) -> Result<Option<String>> {
    if prepared.vitest_projects().is_none() {
        return Ok(None);
    }
    let root = &prepared.root;
    for warning in
        configured_plan::vitest_setup_fallback::warnings(root, prepared.vitest_projects())
    {
        if warnings_seen.insert(warning_key(&warning)) {
            warnings.push(warning);
        }
    }
    let mut discovered = prepared.discover_tests(TestFramework::Vitest)?;
    if !include_glob.is_empty() {
        discovered
            .tests
            .retain(|test| include_glob.is_match(&relative_path(root, test)));
    }
    let used = selected_map
        .values()
        .map(|test| test.test_file.clone())
        .collect::<HashSet<_>>();
    let Some(fallback) = configured_plan::vitest_setup_fallback::selection(
        root,
        changed_files,
        deleted_files,
        prepared.vitest_projects(),
        &discovered,
        &used,
        usize::MAX,
    ) else {
        return Ok(None);
    };
    for test in fallback.picked {
        selected_map
            .entry(no_mistakes_invocation::RepoPath::resolve_os_path(
                root,
                &test.test_file,
            ))
            .and_modify(|existing| {
                configured_plan_candidates::merge_selected(existing, &test);
            })
            .or_insert(test);
    }
    warnings.extend(fallback.diagnostics);
    Ok(Some(fallback.reason))
}
