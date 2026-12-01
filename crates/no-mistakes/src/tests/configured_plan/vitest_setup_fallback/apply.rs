// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::*;

#[expect(
    clippy::too_many_arguments,
    reason = "Setup fallback merges project-scoped candidates into the existing bounded selection and group state."
)]
pub(in crate::tests::configured_plan) fn apply_selection(
    framework: TestFramework,
    root: &Path,
    changed_files: &[PathBuf],
    deleted_files: &[PathBuf],
    projects: Option<&[ConfigProject]>,
    discovered: &DiscoveredTests,
    used: &mut HashSet<String>,
    selected_map: &mut BTreeMap<PathBuf, SelectedTest>,
    group_results: &mut Vec<TestPlanGroupResult>,
    fallback_reasons: &mut Vec<String>,
    diagnostics: &mut Vec<Warning>,
    dependency_group: Option<(usize, usize)>,
    remaining_global: usize,
    has_global_limit: bool,
    all_test_count: usize,
) -> Option<usize> {
    if framework != TestFramework::Vitest || all_test_count == 0 {
        return None;
    }
    let fallback_remaining = dependency_group
        .map_or(remaining_global, |(_, remaining)| remaining)
        .min(remaining_global);
    let SetupFallback {
        reason,
        picked,
        diagnostics: selected_diagnostics,
    } = selection(
        root,
        changed_files,
        deleted_files,
        projects,
        discovered,
        used,
        fallback_remaining,
    )?;
    diagnostics.extend(selected_diagnostics);
    for test in &picked {
        used.insert(test.test_file.clone());
        selected_map
            .entry(root.join(&test.test_file))
            .and_modify(|entry| merge_selected(entry, test))
            .or_insert_with(|| test.clone());
    }
    if !picked.is_empty() {
        if let Some((index, _)) = dependency_group {
            let group = &mut group_results[index];
            group
                .selected
                .extend(picked.iter().map(|test| test.test_file.clone()));
            group.remaining = all_test_count.saturating_sub(used.len());
        } else {
            group_results.push(TestPlanGroupResult {
                r#type: "dependencies".to_string(),
                selected: picked.iter().map(|test| test.test_file.clone()).collect(),
                remaining: all_test_count.saturating_sub(used.len()),
                limit: has_global_limit.then_some(fallback_remaining),
            });
        }
    }
    if !fallback_reasons.contains(&reason) {
        fallback_reasons.push(reason);
    }
    Some(picked.len())
}
