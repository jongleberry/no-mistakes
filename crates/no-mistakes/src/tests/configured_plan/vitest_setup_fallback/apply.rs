// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::*;
use crate::tests::configured_plan::vitest_setup_groups::{
    VitestSetupFallbackInputs, VitestSetupSelection,
};

pub(in crate::tests::configured_plan) fn apply_selection(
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
        used,
        selected_map,
        group_results,
        fallback_reasons,
    } = selection_state;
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
            .entry(crate::config::resolve(root, Path::new(&test.test_file)))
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
