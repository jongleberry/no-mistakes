use crate::configured_plan_candidates::{first_take, merge_selected, stable_take};
use no_mistakes_core::codebase::test_discovery::DiscoveredTests;
use no_mistakes_core::tests::{
    push_unique_warnings, SelectedTest, TestPlan, TestPlanGroupResult, Warning,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub fn attach_targets(plan: &mut TestPlan, root: &Path, discovered: &DiscoveredTests) {
    for test in &mut plan.selected_tests {
        if test.targets.is_empty() {
            let path = no_mistakes_core::config::resolve(root, Path::new(&test.test_file));
            if let Some(targets) = discovered.targets_by_path.get(&path) {
                test.targets = targets.clone();
            }
        }
    }
    attach_command_warnings(plan, root, discovered);
}

#[doc(hidden)]
pub fn attach_command_warnings(plan: &mut TestPlan, root: &Path, discovered: &DiscoveredTests) {
    let command_warnings = plan.selected_tests.iter().filter_map(|test| {
        let path = no_mistakes_core::config::resolve(root, Path::new(&test.test_file));
        let warning = discovered.command_warnings.get(&path)?;
        Some(Warning {
            r#type: warning.r#type.clone(),
            message: warning.message.clone(),
            file: warning.file.clone(),
            line: None,
        })
    });
    push_unique_warnings(&mut plan.warnings, command_warnings);
}

pub(super) fn sorted_selected_tests(
    selected_map: BTreeMap<PathBuf, SelectedTest>,
) -> Vec<SelectedTest> {
    let mut selected_tests: Vec<SelectedTest> = selected_map.into_values().collect();
    for test in &mut selected_tests {
        test.reasons
            .sort_by(|a, b| a.changed_file.cmp(&b.changed_file));
    }
    selected_tests.sort_by(|a, b| a.test_file.cmp(&b.test_file));
    selected_tests
}

pub(super) fn sorted_warnings(mut warnings: Vec<Warning>) -> Vec<Warning> {
    warnings.sort_by(|a, b| {
        (&a.file, a.line, &a.r#type, &a.message).cmp(&(&b.file, b.line, &b.r#type, &b.message))
    });
    warnings
}

pub(super) fn select_limited_group_candidates(
    candidates: Vec<SelectedTest>,
    limit: usize,
    sample_when_limited: bool,
) -> Vec<SelectedTest> {
    if limit == 0 {
        Vec::new()
    } else if sample_when_limited && candidates.len() > limit {
        stable_take(candidates, limit)
    } else {
        first_take(candidates, limit)
    }
}

/// Spend the `direct` budget on changed tests first so `sampleWhenLimited`
/// hashing cannot evict a self-selected test in favor of a 1-hop importer.
pub(super) fn select_limited_direct_candidates(
    candidates: Vec<SelectedTest>,
    limit: usize,
    sample_when_limited: bool,
) -> Vec<SelectedTest> {
    if limit == 0 {
        return Vec::new();
    }
    let (selves, hops): (Vec<SelectedTest>, Vec<SelectedTest>) = candidates
        .into_iter()
        .partition(|test| test.reasons.iter().any(|reason| reason.via == ["self"]));
    let mut picked = select_limited_group_candidates(selves, limit, sample_when_limited);
    let remaining = limit.saturating_sub(picked.len());
    if remaining > 0 {
        picked.extend(select_limited_group_candidates(
            hops,
            remaining,
            sample_when_limited,
        ));
    }
    picked
}

pub(super) fn append_native_fallback_picks(
    root: &Path,
    all_tests: &[PathBuf],
    limit: Option<usize>,
    candidates: Vec<SelectedTest>,
    used: &mut std::collections::HashSet<String>,
    selected_map: &mut BTreeMap<PathBuf, SelectedTest>,
    group_results: &mut Vec<TestPlanGroupResult>,
) {
    // Existing picks still need fallback evidence but consume no additional slots.
    let mut candidates = candidates;
    candidates.retain(|test| {
        let path = no_mistakes_core::config::resolve(root, Path::new(&test.test_file));
        if let Some(existing) = selected_map.get_mut(&path) {
            merge_selected(existing, test);
            return false;
        }
        true
    });
    let count = candidates.len();
    let picked = stable_take(candidates, limit.unwrap_or(count));
    for test in &picked {
        used.insert(test.test_file.clone());
        selected_map
            .entry(no_mistakes_core::config::resolve(
                root,
                Path::new(&test.test_file),
            ))
            .or_insert_with(|| test.clone());
    }
    if count > 0 {
        group_results.push(TestPlanGroupResult {
            r#type: "dependencies".to_string(),
            truncation: no_mistakes_core::tests::GroupTruncation::new(picked.len(), count),
            selected: picked.iter().map(|test| test.test_file.clone()).collect(),
            remaining: all_tests.len().saturating_sub(used.len()),
            limit,
        });
    }
}
