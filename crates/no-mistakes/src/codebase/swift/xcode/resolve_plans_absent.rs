use super::resolve_plans::{ConfiguredPlan, GroupKey, InferredGroup};
use super::resolve_plans_apply::plan_has_container_ref;
use super::types::{ParsedXcodeTestPlan, SwiftXcodeDiagnostic, TestPlanContainer};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) fn plan_matches_absent(plan: &ParsedXcodeTestPlan, group: &InferredGroup) -> bool {
    plan.targets.iter().any(|t| {
        matches!(t.container_path, TestPlanContainer::Absent)
            && group.member_test_targets.contains(&t.name)
    })
}

pub(super) fn diagnose_absent_plans(
    plans: &[ConfiguredPlan],
    groups: &BTreeMap<GroupKey, InferredGroup>,
    explicitly_bound: &BTreeSet<PathBuf>,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) {
    let inferred_count = groups.len();
    for entry in plans {
        let ConfiguredPlan::Parsed(plan) = entry else {
            continue;
        };
        if plan_has_container_ref(plan) || plan.has_incomplete_entry {
            continue;
        }
        if explicitly_bound.contains(&plan.path) {
            for group in groups.values().filter(|g| plan_matches_absent(plan, g)) {
                diagnostics.push(SwiftXcodeDiagnostic {
                    path: group.container_path.clone(),
                    message: format!(
                        "Configured `.xctestplan` `{}` has no `containerPath` and is already bound by another container; set `testPlan` under `tests.swift.xcode`",
                        plan.name
                    ),
                });
            }
            continue;
        }
        let has_absent = plan
            .targets
            .iter()
            .any(|t| matches!(t.container_path, TestPlanContainer::Absent));
        let single_ok = inferred_count == 1
            && has_absent
            && groups
                .values()
                .next()
                .is_some_and(|g| plan_matches_absent(plan, g));
        if !single_ok {
            diagnostics.push(SwiftXcodeDiagnostic {
                path: plan.path.clone(),
                message: if inferred_count > 1 && has_absent {
                    "`.xctestplan` has no `containerPath` and multiple Xcode containers have no explicit `testPlan`; set `testPlan` under `tests.swift.xcode`"
                } else {
                    "`.xctestplan` has no `containerPath` and matches no configured Xcode test target; set `testPlan` under `tests.swift.xcode`"
                }
                .to_string(),
            });
        }
    }
}
