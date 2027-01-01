use super::{
    merge_selected_by_test_file, relative_path, warning_key, GlobMatcher, HashMap, HashSet,
    PathBuf, Result, SelectedTest, Warning, WarningKey,
};
use crate::prepared_plan;
use no_mistakes_core::tests::TestFramework;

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
    let root = &prepared.root;
    let mut reasons = Vec::new();
    for framework in [
        TestFramework::Vitest,
        TestFramework::Jest,
        TestFramework::Playwright,
    ] {
        let Some(projects) = prepared.setup_projects(framework) else {
            continue;
        };
        for warning in crate::configured_plan::vitest_setup_fallback::warnings_for_framework(
            framework,
            root,
            Some(projects),
        ) {
            if warnings_seen.insert(warning_key(&warning)) {
                warnings.push(warning);
            }
        }
        let mut discovered = prepared.discover_tests(framework)?;
        if !include_glob.is_empty() {
            discovered
                .tests
                .retain(|test| include_glob.is_match(&relative_path(root, test)));
        }
        if framework == TestFramework::Vitest {
            crate::configured_plan::vitest_alias_fallback::apply_union(
                root,
                (changed_files, deleted_files),
                projects,
                &discovered,
                Some(prepared.test_filter()),
                selected_map,
                (warnings, warnings_seen),
                &mut reasons,
            );
        }
        let used = selected_map
            .values()
            .map(|test| test.test_file.clone())
            .collect::<HashSet<_>>();
        let Some(fallback) = crate::configured_plan::vitest_setup_fallback::selection_for_framework(
            framework,
            root,
            (changed_files, deleted_files),
            Some(projects),
            &discovered,
            &used,
            usize::MAX,
        ) else {
            continue;
        };
        for test in fallback.picked {
            merge_selected_by_test_file(root, selected_map, &test);
        }
        warnings.extend(fallback.diagnostics);
        reasons.push(fallback.reason);
    }
    Ok((!reasons.is_empty()).then(|| reasons.join("; ")))
}
