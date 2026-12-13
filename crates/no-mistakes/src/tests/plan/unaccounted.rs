use crate::tests::configured_plan::{discover_framework_tests_from_prepared, environment};
use crate::tests::configured_plan_candidates::selected_from_paths;
use crate::tests::prepared_plan::PreparedTestPlanRequest;
use crate::tests::{PlanArgs, TestPlan, TestPlanGroupResult};
use anyhow::Result;
use std::collections::{BTreeMap, HashSet};

impl TestPlan {
    pub(crate) fn unaccounted_warning(&self) -> Option<String> {
        (!self.unaccounted_changed_files.is_empty()).then(|| {
            format!(
                "No selected test or reason accounted for these changed files: {}",
                self.unaccounted_changed_files.join(", ")
            )
        })
    }
}

pub(super) fn apply(
    args: &PlanArgs,
    prepared: &PreparedTestPlanRequest,
    plan: &mut TestPlan,
) -> Result<()> {
    let mut accounted = HashSet::new();
    for test in &plan.selected_tests {
        accounted.insert(&test.test_file);
        accounted.extend(test.reasons.iter().map(|reason| &reason.changed_file));
    }
    for (alias, target) in &prepared.collected.manual_aliases {
        if accounted.contains(target) {
            accounted.insert(alias);
        }
    }
    plan.unaccounted_changed_files = plan
        .changed_files
        .iter()
        .filter(|file| !accounted.contains(*file))
        .cloned()
        .collect();

    let Some(framework) = args.framework else {
        return Ok(());
    };
    if args.direct_test_owner
        || plan.unaccounted_changed_files.is_empty()
        || !environment::configured_environment(args, framework, &prepared.config)?
            .unaccounted_changed_files_fallback
    {
        return Ok(());
    }

    // Preserve the evidence that prompted fallback, including earlier scoped picks.
    let discovered = discover_framework_tests_from_prepared(args, framework, prepared)?;
    let mut selected = std::mem::take(&mut plan.selected_tests)
        .into_iter()
        .map(|test| (test.test_file.clone(), test))
        .collect::<BTreeMap<_, _>>();
    let mut added = Vec::new();
    let tests = selected_from_paths(&prepared.root, &discovered.tests, "unaccounted", None);
    for (path, candidate) in discovered.tests.iter().zip(tests) {
        let test = selected
            .entry(candidate.test_file.clone())
            .or_insert_with(|| {
                added.push(candidate.test_file.clone());
                candidate
            });
        if let Some(targets) = discovered.targets_by_path.get(path) {
            test.targets = targets.clone();
        }
    }
    plan.selected_tests = selected.into_values().collect();
    added.sort();
    plan.groups.push(TestPlanGroupResult {
        r#type: "unaccounted".into(),
        selected: added,
        remaining: 0,
        limit: None,
        truncation: None,
    });
    plan.fallback_triggered = true;
    let reason = format!(
        "Unaccounted changed files triggered selection of all eligible tests: {}",
        plan.unaccounted_changed_files.join(", ")
    );
    plan.fallback_reason = Some(match plan.fallback_reason.take() {
        Some(previous) => format!("{previous}. {reason}"),
        None => reason,
    });
    Ok(())
}
