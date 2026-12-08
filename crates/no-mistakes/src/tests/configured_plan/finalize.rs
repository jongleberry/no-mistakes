use crate::tests::configured_plan_candidates::{first_take, merge_selected, stable_take};
use crate::tests::{SelectedTest, TestPlan, TestPlanGroupResult, Warning};
use no_mistakes::codebase::test_discovery::DiscoveredTests;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) fn attach_targets(plan: &mut TestPlan, root: &Path, discovered: &DiscoveredTests) {
    for test in &mut plan.selected_tests {
        if test.targets.is_empty() {
            let path = crate::config::resolve(root, Path::new(&test.test_file));
            if let Some(targets) = discovered.targets_by_path.get(&path) {
                test.targets = targets.clone();
            }
        }
    }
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

pub(super) fn empty_group_result(
    group_type: &str,
    remaining: usize,
    limit: Option<usize>,
) -> TestPlanGroupResult {
    TestPlanGroupResult {
        r#type: group_type.to_string(),
        selected: Vec::new(),
        remaining,
        limit,
    }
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

pub(super) fn untraceable_dependency_warning(lockfile: &str, package_name: &str) -> Warning {
    Warning {
        r#type: "package-dependency-untraceable".to_string(),
        message: format!(
            "`{lockfile}` changed `{package_name}` without a causal path to a configured test; full-suite selection requires global fallback opt-in",
        ),
        file: lockfile.to_string(),
        line: None,
    }
}

pub(super) fn append_native_fallback_picks(
    root: &Path,
    all_tests: &[PathBuf],
    limit: Option<usize>,
    picked: Vec<SelectedTest>,
    used: &mut std::collections::HashSet<String>,
    selected_map: &mut BTreeMap<PathBuf, SelectedTest>,
    group_results: &mut Vec<TestPlanGroupResult>,
) {
    for test in &picked {
        used.insert(test.test_file.clone());
        selected_map
            .entry(crate::config::resolve(root, Path::new(&test.test_file)))
            .and_modify(|entry| merge_selected(entry, test))
            .or_insert_with(|| test.clone());
    }
    if !picked.is_empty() {
        group_results.push(TestPlanGroupResult {
            r#type: "dependencies".to_string(),
            selected: picked.iter().map(|test| test.test_file.clone()).collect(),
            remaining: all_tests.len().saturating_sub(used.len()),
            limit,
        });
    }
}
