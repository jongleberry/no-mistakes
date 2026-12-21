use super::resolve::normalize_test_plan_name;
use super::test_plan;
use super::types::{
    ParsedXcodeTestPlan, SwiftXcodeBinding, SwiftXcodeDiagnostic, TestPlanContainer,
};
use crate::codebase::swift::SwiftPackageFacts;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use no_mistakes_invocation::RepoPath;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) struct PlanApplyCtx<'a> {
    pub root: &'a Path,
    pub configured_plans: &'a [ParsedXcodeTestPlan],
    pub parsed_by_path: &'a mut BTreeMap<PathBuf, Option<ParsedXcodeTestPlan>>,
    pub sources: Option<&'a SourceStore>,
    pub diagnostics: &'a mut Vec<SwiftXcodeDiagnostic>,
}

pub(super) fn apply_all_test_plans(packages: &mut [SwiftPackageFacts], ctx: &mut PlanApplyCtx<'_>) {
    for package in packages.iter_mut() {
        let Some(origin) = package.xcode.as_mut() else {
            continue;
        };
        let project_path = origin.project_path.clone();
        for binding in &mut origin.bindings {
            apply_binding_test_plans(&project_path, binding, &mut package.manifest_paths, ctx);
        }
        package.manifest_paths.sort();
        package.manifest_paths.dedup();
    }

    report_unmatched_plan_containers(packages, ctx.parsed_by_path, ctx.diagnostics);
}

fn apply_binding_test_plans(
    project_path: &Path,
    binding: &mut SwiftXcodeBinding,
    manifest_paths: &mut Vec<PathBuf>,
    ctx: &mut PlanApplyCtx<'_>,
) {
    if let Some(raw) = binding.raw_test_plan.clone() {
        apply_explicit_test_plan(project_path, binding, &raw, manifest_paths, ctx);
        return;
    }
    let matching: Vec<&ParsedXcodeTestPlan> = ctx
        .configured_plans
        .iter()
        .filter(|plan| plan_matches_binding(plan, project_path, binding))
        .collect();
    match matching.as_slice() {
        [] => {}
        [plan] => {
            binding.test_plan = Some(plan.name.clone());
            apply_single_test_plan(project_path, binding, manifest_paths, plan);
        }
        many => {
            let mut names: Vec<&str> = many.iter().map(|plan| plan.name.as_str()).collect();
            names.sort_unstable();
            names.dedup();
            ctx.diagnostics.push(SwiftXcodeDiagnostic {
                path: binding.container_path.clone(),
                message: format!(
                    "Multiple configured `.xctestplan` files reference this container ({}); set `testPlan` under `tests.swift.xcode`",
                    names.join(", ")
                ),
            });
        }
    }
}

fn apply_explicit_test_plan(
    project_path: &Path,
    binding: &mut SwiftXcodeBinding,
    raw: &str,
    manifest_paths: &mut Vec<PathBuf>,
    ctx: &mut PlanApplyCtx<'_>,
) {
    let trimmed = raw.trim();
    let wanted = binding
        .test_plan
        .clone()
        .unwrap_or_else(|| normalize_test_plan_name(trimmed));
    if is_test_plan_path(trimmed) {
        let plan_path = normalize_path(&RepoPath::resolve_os_path(ctx.root, trimmed));
        let entry = ctx
            .parsed_by_path
            .entry(plan_path.clone())
            .or_insert_with(|| {
                test_plan::parse_test_plan(&plan_path, ctx.sources, ctx.diagnostics)
            });
        if let Some(plan) = entry.as_ref() {
            apply_single_test_plan(project_path, binding, manifest_paths, plan);
        }
        return;
    }
    let matched: Vec<&ParsedXcodeTestPlan> = ctx
        .configured_plans
        .iter()
        .filter(|plan| plan.name == wanted)
        .collect();
    if matched.is_empty() {
        ctx.diagnostics.push(SwiftXcodeDiagnostic {
            path: binding.container_path.clone(),
            message: format!(
                "Configured `testPlan` `{wanted}` does not match any loaded `.xctestplan` file"
            ),
        });
        return;
    }
    for plan in matched {
        apply_single_test_plan(project_path, binding, manifest_paths, plan);
    }
}

fn is_test_plan_path(raw: &str) -> bool {
    raw.ends_with(".xctestplan") || raw.contains('/') || raw.contains('\\')
}

fn plan_matches_binding(
    plan: &ParsedXcodeTestPlan,
    project_path: &Path,
    binding: &SwiftXcodeBinding,
) -> bool {
    plan.targets
        .iter()
        .any(|target| match &target.container_path {
            TestPlanContainer::Resolved(path) => {
                path == project_path || path == &binding.container_path
            }
            TestPlanContainer::Absent | TestPlanContainer::Unresolved => false,
        })
}

fn apply_single_test_plan(
    project_path: &Path,
    binding: &mut SwiftXcodeBinding,
    manifest_paths: &mut Vec<PathBuf>,
    plan: &ParsedXcodeTestPlan,
) {
    binding.has_test_plan = true;
    manifest_paths.push(plan.path.clone());
    for target in &plan.targets {
        let applies = match &target.container_path {
            TestPlanContainer::Absent => true,
            TestPlanContainer::Resolved(path) => {
                path == project_path || path == &binding.container_path
            }
            TestPlanContainer::Unresolved => false,
        };
        if !applies {
            continue;
        }
        if target.enabled {
            binding
                .plan_enabled_test_targets
                .insert(target.name.clone());
        } else {
            binding.disabled_test_targets.insert(target.name.clone());
        }
    }
}

fn report_unmatched_plan_containers(
    packages: &[SwiftPackageFacts],
    parsed_by_path: &BTreeMap<PathBuf, Option<ParsedXcodeTestPlan>>,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) {
    let mut known_paths = BTreeSet::new();
    for package in packages {
        if let Some(origin) = &package.xcode {
            known_paths.insert(origin.project_path.clone());
            for binding in &origin.bindings {
                known_paths.insert(binding.container_path.clone());
            }
        }
    }
    for plan in parsed_by_path.values().flatten() {
        let has_resolved = plan
            .targets
            .iter()
            .any(|t| matches!(t.container_path, TestPlanContainer::Resolved(_)));
        let any_matched = plan.targets.iter().any(|t| match &t.container_path {
            TestPlanContainer::Resolved(path) => known_paths.contains(path),
            TestPlanContainer::Absent | TestPlanContainer::Unresolved => false,
        });
        if has_resolved && !any_matched {
            diagnostics.push(SwiftXcodeDiagnostic {
                path: plan.path.clone(),
                message: "`.xctestplan` `containerPath` values match no configured Xcode project"
                    .to_string(),
            });
        }
    }
}
