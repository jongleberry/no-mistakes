use super::resolve::normalize_test_plan_name;
use super::resolve_plans::{ConfiguredPlan, PlanApplyCtx};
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

pub(super) fn load_configured_plans(
    root: &Path,
    raw_plans: &[String],
    sources: Option<&SourceStore>,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> (
    Vec<ConfiguredPlan>,
    BTreeMap<PathBuf, Option<ParsedXcodeTestPlan>>,
) {
    let mut configured = Vec::new();
    let mut by_path = BTreeMap::new();
    for raw_plan in raw_plans {
        let plan_path = normalize_path(&RepoPath::resolve_os_path(root, raw_plan));
        if by_path.contains_key(&plan_path) {
            continue;
        }
        let parsed = test_plan::parse_test_plan(&plan_path, sources, diagnostics);
        match parsed.clone() {
            Some(plan) => configured.push(ConfiguredPlan::Parsed(plan)),
            None => {
                let name = plan_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_string();
                configured.push(ConfiguredPlan::Unreadable { name });
            }
        }
        by_path.insert(plan_path, parsed);
    }
    (configured, by_path)
}

pub(super) fn plan_has_container_ref(plan: &ParsedXcodeTestPlan) -> bool {
    plan.targets
        .iter()
        .any(|t| t.container_path.has_container_ref())
}

pub(super) fn apply_explicit_test_plan(
    project_path: &Path,
    binding: &mut SwiftXcodeBinding,
    raw: &str,
    manifest_paths: &mut Vec<PathBuf>,
    explicitly_bound: &mut BTreeSet<PathBuf>,
    ctx: &mut PlanApplyCtx<'_>,
) {
    let trimmed = raw.trim();
    let wanted = binding
        .test_plan
        .clone()
        .unwrap_or_else(|| normalize_test_plan_name(trimmed));
    if trimmed.ends_with(".xctestplan") || trimmed.contains('/') || trimmed.contains('\\') {
        let plan_path = normalize_path(&RepoPath::resolve_os_path(ctx.root, trimmed));
        let entry = ctx
            .parsed_by_path
            .entry(plan_path.clone())
            .or_insert_with(|| {
                test_plan::parse_test_plan(&plan_path, ctx.sources, ctx.diagnostics)
            });
        if let Some(plan) = entry.as_ref() {
            explicitly_bound.insert(plan.path.clone());
            apply_single_test_plan(project_path, binding, manifest_paths, plan);
        }
        return;
    }
    let matched: Vec<&ParsedXcodeTestPlan> = ctx
        .configured_plans
        .iter()
        .filter_map(|entry| match entry {
            ConfiguredPlan::Parsed(plan) if plan.name == wanted => Some(plan),
            _ => None,
        })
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
        explicitly_bound.insert(plan.path.clone());
        apply_single_test_plan(project_path, binding, manifest_paths, plan);
    }
}

pub(super) fn apply_single_test_plan(
    project_path: &Path,
    binding: &mut SwiftXcodeBinding,
    manifest_paths: &mut Vec<PathBuf>,
    plan: &ParsedXcodeTestPlan,
) {
    if !plan.has_incomplete_entry {
        binding.excludes_unlisted_targets = true;
    }
    manifest_paths.push(plan.path.clone());
    for target in &plan.targets {
        let applies = matches!(target.container_path, TestPlanContainer::Absent)
            || target
                .container_path
                .matches_binding(project_path, &binding.container_path);
        if !applies {
            continue;
        }
        if target.enabled {
            binding
                .plan_enabled_test_targets
                .insert(target.name.clone());
            if target.filter.is_active() {
                binding
                    .target_filters
                    .entry(target.name.clone())
                    .and_modify(|existing| existing.merge_with(target.filter.clone()))
                    .or_insert_with(|| target.filter.clone());
            }
        } else {
            binding.disabled_test_targets.insert(target.name.clone());
        }
    }
}

pub(super) fn report_unmatched_plan_containers(
    packages: &[SwiftPackageFacts],
    parsed_by_path: &BTreeMap<PathBuf, Option<ParsedXcodeTestPlan>>,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) {
    let bindings: Vec<(&Path, &Path)> = packages
        .iter()
        .filter_map(|pkg| pkg.xcode.as_ref())
        .flat_map(|origin| {
            origin
                .bindings
                .iter()
                .map(move |b| (origin.project_path.as_path(), b.container_path.as_path()))
        })
        .collect();
    for plan in parsed_by_path.values().flatten() {
        if plan_has_container_ref(plan)
            && !plan.targets.iter().any(|t| {
                bindings
                    .iter()
                    .any(|(proj, cont)| t.container_path.matches_binding(proj, cont))
            })
        {
            diagnostics.push(SwiftXcodeDiagnostic {
                path: plan.path.clone(),
                message: "`.xctestplan` `containerPath` values match no configured Xcode project"
                    .to_string(),
            });
        }
    }
}
