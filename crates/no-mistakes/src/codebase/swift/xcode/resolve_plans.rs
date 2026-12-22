use super::resolve_plans_apply::{
    apply_explicit_test_plan, apply_single_test_plan, plan_has_container_ref,
    report_unmatched_plan_containers,
};
use super::types::{ParsedXcodeTestPlan, SwiftXcodeDiagnostic, TestPlanContainer};
use crate::codebase::swift::SwiftPackageFacts;
use crate::codebase::ts_source::SourceStore;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) struct PlanApplyCtx<'a> {
    pub root: &'a Path,
    pub configured_plans: &'a [ParsedXcodeTestPlan],
    pub parsed_by_path: &'a mut BTreeMap<PathBuf, Option<ParsedXcodeTestPlan>>,
    pub sources: Option<&'a SourceStore>,
    pub diagnostics: &'a mut Vec<SwiftXcodeDiagnostic>,
}

type GroupKey = (PathBuf, bool, Option<String>);

struct InferredGroup {
    container_path: PathBuf,
    members: Vec<(usize, usize)>,
    member_projects: Vec<PathBuf>,
    member_test_targets: BTreeSet<String>,
}

pub(super) fn apply_all_test_plans(packages: &mut [SwiftPackageFacts], ctx: &mut PlanApplyCtx<'_>) {
    let mut explicitly_bound_plans = BTreeSet::new();
    let mut groups: BTreeMap<GroupKey, InferredGroup> = BTreeMap::new();

    for (pkg_idx, package) in packages.iter_mut().enumerate() {
        let Some(origin) = package.xcode.as_mut() else {
            continue;
        };
        let project_path = origin.project_path.clone();
        let test_targets: Vec<String> = package
            .targets
            .values()
            .filter(|t| t.is_test)
            .map(|t| t.name.clone())
            .collect();
        for (bind_idx, binding) in origin.bindings.iter_mut().enumerate() {
            if let Some(raw) = binding.raw_test_plan.clone() {
                apply_explicit_test_plan(
                    &project_path,
                    binding,
                    &raw,
                    &mut package.manifest_paths,
                    &mut explicitly_bound_plans,
                    ctx,
                );
                continue;
            }
            let key = (
                binding.container_path.clone(),
                binding.is_workspace,
                binding.scheme.clone(),
            );
            let group = groups.entry(key).or_insert_with(|| InferredGroup {
                container_path: binding.container_path.clone(),
                members: Vec::new(),
                member_projects: Vec::new(),
                member_test_targets: BTreeSet::new(),
            });
            group.members.push((pkg_idx, bind_idx));
            group.member_projects.push(project_path.clone());
            group
                .member_test_targets
                .extend(test_targets.iter().cloned());
        }
    }

    apply_inferred_groups(packages, &groups, &explicitly_bound_plans, ctx);

    for package in packages.iter_mut() {
        package.manifest_paths.sort();
        package.manifest_paths.dedup();
    }
    report_unmatched_plan_containers(packages, ctx.parsed_by_path, ctx.diagnostics);
}

fn apply_inferred_groups(
    packages: &mut [SwiftPackageFacts],
    groups: &BTreeMap<GroupKey, InferredGroup>,
    explicitly_bound: &BTreeSet<PathBuf>,
    ctx: &mut PlanApplyCtx<'_>,
) {
    let inferred_count = groups.len();
    if inferred_count == 0 {
        return;
    }
    for plan in ctx.configured_plans {
        if plan_has_container_ref(plan) || plan.has_incomplete_entry {
            continue;
        }
        if explicitly_bound.contains(&plan.path) {
            for group in groups.values() {
                if plan_matches_absent(plan, group) {
                    ctx.diagnostics.push(SwiftXcodeDiagnostic {
                        path: group.container_path.clone(),
                        message: format!(
                            "Configured `.xctestplan` `{}` has no `containerPath` and is already bound by another container; set `testPlan` under `tests.swift.xcode`",
                            plan.name
                        ),
                    });
                }
            }
            continue;
        }
        let has_absent = plan
            .targets
            .iter()
            .any(|t| matches!(t.container_path, TestPlanContainer::Absent));
        let single_matches = inferred_count == 1
            && has_absent
            && groups
                .values()
                .next()
                .is_some_and(|g| plan_matches_absent(plan, g));
        if !single_matches {
            let msg = if inferred_count > 1 && has_absent {
                "`.xctestplan` has no `containerPath` and multiple Xcode containers have no explicit `testPlan`; set `testPlan` under `tests.swift.xcode`"
            } else {
                "`.xctestplan` has no `containerPath` and matches no configured Xcode test target; set `testPlan` under `tests.swift.xcode`"
            };
            ctx.diagnostics.push(SwiftXcodeDiagnostic {
                path: plan.path.clone(),
                message: msg.to_string(),
            });
        }
    }

    for group in groups.values() {
        let matching: Vec<&ParsedXcodeTestPlan> = ctx
            .configured_plans
            .iter()
            .filter(|plan| plan_matches_group(plan, group, inferred_count, explicitly_bound))
            .collect();
        match matching.as_slice() {
            [] => {}
            [plan] => {
                for &(pkg_idx, bind_idx) in &group.members {
                    let pkg = &mut packages[pkg_idx];
                    let project_path = pkg.xcode.as_ref().unwrap().project_path.clone();
                    let binding = &mut pkg.xcode.as_mut().unwrap().bindings[bind_idx];
                    binding.test_plan = Some(plan.name.clone());
                    apply_single_test_plan(&project_path, binding, &mut pkg.manifest_paths, plan);
                }
            }
            many => {
                let mut names: Vec<&str> = many.iter().map(|p| p.name.as_str()).collect();
                names.sort_unstable();
                names.dedup();
                ctx.diagnostics.push(SwiftXcodeDiagnostic {
                    path: group.container_path.clone(),
                    message: format!(
                        "Multiple configured `.xctestplan` files reference this container ({}); set `testPlan` under `tests.swift.xcode`",
                        names.join(", ")
                    ),
                });
            }
        }
    }
}

fn plan_matches_absent(plan: &ParsedXcodeTestPlan, group: &InferredGroup) -> bool {
    plan.targets.iter().any(|t| {
        matches!(t.container_path, TestPlanContainer::Absent)
            && group.member_test_targets.contains(&t.name)
    })
}

fn plan_matches_group(
    plan: &ParsedXcodeTestPlan,
    group: &InferredGroup,
    inferred_count: usize,
    explicitly_bound: &BTreeSet<PathBuf>,
) -> bool {
    if plan.has_incomplete_entry {
        return false;
    }
    if plan_has_container_ref(plan) {
        return plan.targets.iter().any(|t| {
            group.member_projects.iter().any(|proj| {
                t.container_path
                    .matches_binding(proj, &group.container_path)
            })
        });
    }
    inferred_count == 1
        && !explicitly_bound.contains(&plan.path)
        && plan_matches_absent(plan, group)
}
