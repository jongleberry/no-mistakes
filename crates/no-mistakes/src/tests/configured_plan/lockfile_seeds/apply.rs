use super::{
    fallback_plan, merge_selected, BTreeMap, DiscoveredTests, FallbackRequest, HashSet,
    LockfileSeedResult, Path, PathBuf, Result, SelectedTest, TestPlan, TestPlanGroupResult,
};

pub(in crate::tests::configured_plan) struct LockfileSeedApplication<'a> {
    pub(in crate::tests::configured_plan) root: &'a Path,
    pub(in crate::tests::configured_plan) global_config_fallback: bool,
    pub(in crate::tests::configured_plan) all_tests: &'a [PathBuf],
    pub(in crate::tests::configured_plan) global_limit: usize,
    pub(in crate::tests::configured_plan) has_global_limit: bool,
    pub(in crate::tests::configured_plan) discovered_tests: &'a DiscoveredTests,
}

pub(in crate::tests::configured_plan) struct LockfileSeedSelection<'a> {
    pub(in crate::tests::configured_plan) selected_map: &'a mut BTreeMap<PathBuf, SelectedTest>,
    pub(in crate::tests::configured_plan) used: &'a mut HashSet<String>,
    pub(in crate::tests::configured_plan) group_results: &'a mut Vec<TestPlanGroupResult>,
}

/// Merge lockfile-seeded candidates into `selected_map` and `group_results`, or return
/// a full-suite fallback plan when `global_config_fallback` is set and there are
/// genuinely untraceable tooling deps. Gaps from `uv.lock`, `poetry.lock`, and
/// `composer.lock` never return a full-suite plan.
pub(in crate::tests::configured_plan) fn apply_lockfile_seeds(
    seed_result: LockfileSeedResult,
    application: LockfileSeedApplication<'_>,
    selection: LockfileSeedSelection<'_>,
) -> Result<Option<TestPlan>> {
    let LockfileSeedApplication {
        root,
        global_config_fallback,
        all_tests,
        global_limit,
        has_global_limit,
        discovered_tests,
    } = application;
    let LockfileSeedSelection {
        selected_map,
        used,
        group_results,
    } = selection;
    if global_config_fallback {
        if let Some(dependency) = seed_result
            .untraceable_dependencies
            .iter()
            .find(|dep| crate::tests::lockfile_changes::native_framework(&dep.lockfile).is_none())
        {
            let changed_file = crate::config::resolve(root, Path::new(&dependency.lockfile));
            let msg = format!(
                "`{}` changed transitive dependency `{}`; falling back to full test suite",
                dependency.lockfile, dependency.package_name,
            );
            let mut plan = fallback_plan(
                root,
                all_tests,
                FallbackRequest {
                    group_type: "dependencies",
                    via: "transitive dependency",
                    changed_file: Some(&changed_file),
                    limit: global_limit,
                    has_limit: has_global_limit,
                    reason: msg,
                },
            );
            super::super::attach_targets(&mut plan, root, discovered_tests);
            return Ok(Some(plan));
        }
    }
    let mut max_to_add = if has_global_limit {
        global_limit.saturating_sub(used.len())
    } else {
        usize::MAX
    };
    if let Some(dep_group) = group_results.iter().find(|g| g.r#type == "dependencies") {
        if let Some(limit_val) = dep_group.limit {
            max_to_add = max_to_add.min(limit_val.saturating_sub(dep_group.selected.len()));
        }
    }
    let mut added = Vec::new();
    let mut omitted = HashSet::new();
    for test in &seed_result.candidates {
        if used.contains(&test.test_file) {
            if let Some(existing) =
                selected_map.get_mut(&crate::config::resolve(root, Path::new(&test.test_file)))
            {
                super::merge::merge_seed(existing, test);
            }
            continue;
        }
        if added.len() >= max_to_add {
            omitted.insert(&test.test_file);
            continue;
        }
        if used.insert(test.test_file.clone()) {
            selected_map
                .entry(crate::config::resolve(root, Path::new(&test.test_file)))
                .and_modify(|entry| merge_selected(entry, test))
                .or_insert_with(|| test.clone());
            added.push(test.test_file.clone());
        }
    }
    let count = added.len() + omitted.len();
    if count > 0 {
        if let Some(dep_group) = group_results
            .iter_mut()
            .find(|g| g.r#type == "dependencies")
        {
            dep_group.extend_candidates(added.into_iter(), count);
            dep_group.remaining = all_tests.len().saturating_sub(used.len());
        } else {
            group_results.push(TestPlanGroupResult {
                r#type: "dependencies".to_string(),
                truncation: crate::tests::GroupTruncation::new(added.len(), count),
                selected: added,
                remaining: all_tests.len().saturating_sub(used.len()),
                limit: has_global_limit.then_some(max_to_add),
            });
        }
    }
    Ok(None)
}
