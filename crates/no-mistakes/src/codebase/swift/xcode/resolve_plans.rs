use super::resolve_plans_absent::{diagnose_absent_plans, plan_matches_absent};
use super::resolve_plans_apply::{
    apply_explicit_test_plan, apply_single_test_plan, plan_has_container_ref,
    report_unmatched_plan_containers,
};
use super::types::{ParsedXcodeTestPlan, SwiftXcodeDiagnostic};
use crate::codebase::swift::SwiftPackageFacts;
use crate::codebase::ts_source::SourceStore;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) enum ConfiguredPlan {
    Parsed(ParsedXcodeTestPlan),
    Unreadable { name: String },
}

pub(super) struct PlanApplyCtx<'a> {
    pub root: &'a Path,
    pub configured_plans: &'a [ConfiguredPlan],
    pub parsed_by_path: &'a mut BTreeMap<PathBuf, Option<ParsedXcodeTestPlan>>,
    pub sources: Option<&'a SourceStore>,
    pub diagnostics: &'a mut Vec<SwiftXcodeDiagnostic>,
}

pub(super) type GroupKey = (PathBuf, bool, Option<String>);

pub(super) struct InferredGroup {
    pub container_path: PathBuf,
    pub members: Vec<(usize, usize)>,
    pub member_projects: Vec<PathBuf>,
    pub member_test_targets: BTreeSet<String>,
}

enum InferredPlanDecision<'a> {
    Apply(&'a ParsedXcodeTestPlan),
    Ambiguous(Vec<String>),
    None,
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
    diagnose_absent_plans(
        ctx.configured_plans,
        groups,
        explicitly_bound,
        ctx.diagnostics,
    );

    for group in groups.values() {
        match decide_inferred_plan(
            ctx.configured_plans,
            group,
            inferred_count,
            explicitly_bound,
        ) {
            InferredPlanDecision::None => {}
            InferredPlanDecision::Apply(plan) => {
                for &(pkg_idx, bind_idx) in &group.members {
                    let pkg = &mut packages[pkg_idx];
                    let project_path = pkg.xcode.as_ref().unwrap().project_path.clone();
                    let binding = &mut pkg.xcode.as_mut().unwrap().bindings[bind_idx];
                    binding.test_plan = Some(plan.name.clone());
                    apply_single_test_plan(&project_path, binding, &mut pkg.manifest_paths, plan);
                }
            }
            InferredPlanDecision::Ambiguous(names) => {
                ctx.diagnostics.push(SwiftXcodeDiagnostic {
                    path: group.container_path.clone(),
                    message: format!(
                        "Multiple configured `.xctestplan` files could apply to this container ({}); set `testPlan` under `tests.swift.xcode`",
                        names.join(", ")
                    ),
                });
            }
        }
    }
}

fn decide_inferred_plan<'a>(
    plans: &'a [ConfiguredPlan],
    group: &InferredGroup,
    inferred_count: usize,
    explicitly_bound: &BTreeSet<PathBuf>,
) -> InferredPlanDecision<'a> {
    let mut competitors: Vec<(String, Option<&'a ParsedXcodeTestPlan>)> = Vec::new();
    for entry in plans {
        match entry {
            ConfiguredPlan::Unreadable { name, .. } => competitors.push((name.clone(), None)),
            ConfiguredPlan::Parsed(plan) => {
                if plan.has_incomplete_entry {
                    competitors.push((plan.name.clone(), None));
                } else if plan_has_container_ref(plan) {
                    if plan.targets.iter().any(|t| {
                        group.member_projects.iter().any(|proj| {
                            t.container_path
                                .matches_binding(proj, &group.container_path)
                        })
                    }) {
                        competitors.push((plan.name.clone(), Some(plan)));
                    }
                } else if plan_matches_absent(plan, group) {
                    let eligible = inferred_count == 1 && !explicitly_bound.contains(&plan.path);
                    competitors.push((plan.name.clone(), eligible.then_some(plan)));
                }
            }
        }
    }
    match competitors.as_slice() {
        [] | [(_, None)] => InferredPlanDecision::None,
        [(_, Some(plan))] => InferredPlanDecision::Apply(plan),
        many => {
            let mut names: Vec<String> = many.iter().map(|(n, _)| n.clone()).collect();
            names.sort();
            names.dedup();
            InferredPlanDecision::Ambiguous(names)
        }
    }
}
