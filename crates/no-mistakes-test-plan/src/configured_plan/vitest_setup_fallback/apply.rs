use super::{
    merge_selected, select_with_budget, Path, SetupFallback, TestFramework, TestPlanGroupResult,
    Warning,
};
use crate::configured_plan::vitest_setup_groups::{
    VitestSetupFallbackInputs, VitestSetupSelection,
};

pub fn apply_selection(
    inputs: &VitestSetupFallbackInputs<'_>,
    selection_state: VitestSetupSelection<'_>,
    diagnostics: &mut Vec<Warning>,
    dependency_group: Option<(usize, usize)>,
    remaining_global: usize,
) -> Option<usize> {
    let VitestSetupFallbackInputs {
        framework,
        root,
        changed_files,
        deleted_files,
        projects,
        discovered,
        has_global_limit,
        all_test_count,
    } = *inputs;
    let VitestSetupSelection {
        counted,
        used,
        selected_map,
        group_results,
        fallback_reasons,
    } = selection_state;
    if !matches!(
        framework,
        TestFramework::Vitest | TestFramework::Jest | TestFramework::Playwright
    ) || all_test_count == 0
    {
        return None;
    }
    let fallback_remaining = dependency_group
        .map_or(remaining_global, |(_, remaining)| remaining)
        .min(remaining_global);
    let SetupFallback {
        reason,
        additional_candidates,
        picked,
        diagnostics: selected_diagnostics,
    } = select_with_budget(
        framework,
        root,
        (changed_files, deleted_files),
        projects,
        discovered,
        used,
        (fallback_remaining, counted),
    )?;
    diagnostics.extend(selected_diagnostics);
    for test in &picked {
        used.insert(test.test_file.clone());
        selected_map
            .entry(no_mistakes_core::config::resolve(
                root,
                Path::new(&test.test_file),
            ))
            .and_modify(|entry| merge_selected(entry, test))
            .or_insert_with(|| test.clone());
    }
    if additional_candidates > 0 {
        if let Some((index, _)) = dependency_group {
            let group = &mut group_results[index];
            group.extend_candidates(
                picked.iter().map(|test| test.test_file.clone()),
                additional_candidates,
            );
            group.remaining = all_test_count.saturating_sub(used.len());
        } else {
            group_results.push(TestPlanGroupResult {
                r#type: "dependencies".to_string(),
                truncation: no_mistakes_core::tests::GroupTruncation::new(
                    picked.len(),
                    additional_candidates,
                ),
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
