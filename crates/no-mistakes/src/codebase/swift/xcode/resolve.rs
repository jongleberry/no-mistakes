use super::types::{ParsedXcodeTestPlan, SwiftXcodeDiagnostic, SwiftXcodeOrigin};
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::schema::XcodeContainerConfig;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

pub(super) fn resolve_container(root: &Path, container: &XcodeContainerConfig) -> PathBuf {
    let trimmed = container.path.trim_end_matches(['/', '\\']);
    normalize_path(&RepoPath::resolve_os_path(root, trimmed))
}

pub(super) fn resolve_scheme(
    container_path: &Path,
    container: &XcodeContainerConfig,
    all_files: &[PathBuf],
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> Option<String> {
    if let Some(scheme) = &container.scheme {
        return Some(scheme.trim().to_string());
    }
    let schemes_dir = container_path.join("xcshareddata").join("xcschemes");
    let mut found: Vec<String> = all_files
        .iter()
        .filter(|path| {
            path.parent() == Some(schemes_dir.as_path())
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("xcscheme"))
        })
        .filter_map(|path| {
            path.file_stem()
                .and_then(|s| s.to_str())
                .map(str::to_string)
        })
        .collect();
    found.sort();
    found.dedup();
    if found.len() == 1 {
        return found.pop();
    }
    diagnostics.push(SwiftXcodeDiagnostic {
        path: container_path.to_path_buf(),
        message: if found.is_empty() {
            "No `scheme` configured and no shared `.xcscheme` found; set `scheme` under `tests.swift.xcode`"
                .to_string()
        } else {
            format!(
                "Multiple shared schemes found ({}); set `scheme` under `tests.swift.xcode`",
                found.join(", ")
            )
        },
    });
    None
}

pub(super) fn apply_test_plans(
    origin: &mut SwiftXcodeOrigin,
    manifest_paths: &mut Vec<PathBuf>,
    plans: &[ParsedXcodeTestPlan],
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) {
    if let Some(wanted) = origin.test_plan.clone() {
        for plan in plans.iter().filter(|plan| plan.name == wanted) {
            apply_single_test_plan(origin, manifest_paths, plan);
        }
        return;
    }
    let matching: Vec<&ParsedXcodeTestPlan> = plans
        .iter()
        .filter(|plan| plan_matches_container(plan, origin))
        .collect();
    match matching.as_slice() {
        [] => {}
        [plan] => {
            origin.test_plan = Some(plan.name.clone());
            apply_single_test_plan(origin, manifest_paths, plan);
        }
        many => {
            let mut names: Vec<&str> = many.iter().map(|plan| plan.name.as_str()).collect();
            names.sort_unstable();
            names.dedup();
            diagnostics.push(SwiftXcodeDiagnostic {
                path: origin.container_path.clone(),
                message: format!(
                    "Multiple configured `.xctestplan` files reference this container ({}); set `testPlan` under `tests.swift.xcode`",
                    names.join(", ")
                ),
            });
        }
    }
}

fn plan_matches_container(plan: &ParsedXcodeTestPlan, origin: &SwiftXcodeOrigin) -> bool {
    plan.targets.iter().any(|target| {
        target.container_path.as_deref() == Some(origin.project_path.as_path())
            || target.container_path.as_deref() == Some(origin.container_path.as_path())
    })
}

fn apply_single_test_plan(
    origin: &mut SwiftXcodeOrigin,
    manifest_paths: &mut Vec<PathBuf>,
    plan: &ParsedXcodeTestPlan,
) {
    origin.has_test_plan = true;
    manifest_paths.push(plan.path.clone());
    for target in &plan.targets {
        let applies = target.container_path.is_none()
            || target.container_path.as_deref() == Some(origin.project_path.as_path())
            || target.container_path.as_deref() == Some(origin.container_path.as_path());
        if !applies {
            continue;
        }
        if target.enabled {
            origin.plan_enabled_test_targets.insert(target.name.clone());
        } else {
            origin.disabled_test_targets.insert(target.name.clone());
        }
    }
}

pub(super) fn normalize_test_plan_name(raw: &str) -> String {
    let trimmed = raw.trim();
    Path::new(trimmed)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|_| trimmed.ends_with(".xctestplan"))
        .unwrap_or(trimmed)
        .to_string()
}

pub(super) fn attach_cross_project_deps(
    packages: &mut [crate::codebase::swift::SwiftPackageFacts],
    seen_projects: &std::collections::BTreeMap<PathBuf, usize>,
    cross_deps: Vec<(usize, String, PathBuf, String)>,
) {
    for (idx, src_target, dep_proj, dep_target) in cross_deps {
        if let Some(&dep_idx) = seen_projects.get(&dep_proj) {
            let dep_root = packages[dep_idx].package_root.clone();
            let rel = relative_path_between(&packages[idx].package_root, &dep_root);
            let identity = format!("xcode-proj-{dep_idx}");
            packages[idx]
                .local_package_bindings
                .insert(rel, identity.clone());
            if let Some(target) = packages[idx].targets.get_mut(&src_target) {
                target.dependencies.push(dep_target.clone());
                target.product_packages.insert(dep_target, identity);
            }
        }
    }
}

pub(super) fn relative_path_between(from: &Path, to: &Path) -> String {
    let from_parts: Vec<_> = from.components().collect();
    let to_parts: Vec<_> = to.components().collect();
    let common = from_parts
        .iter()
        .zip(&to_parts)
        .take_while(|(a, b)| a == b)
        .count();
    let mut rel = PathBuf::new();
    for _ in common..from_parts.len() {
        rel.push("..");
    }
    for part in &to_parts[common..] {
        rel.push(part.as_os_str());
    }
    if rel.as_os_str().is_empty() {
        ".".to_string()
    } else {
        RepoPath::slash_portable_display(&rel)
    }
}
