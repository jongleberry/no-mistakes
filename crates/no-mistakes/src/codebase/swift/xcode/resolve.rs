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
) {
    for plan in plans {
        let name_matches = origin
            .test_plan
            .as_deref()
            .is_some_and(|wanted| wanted == plan.name);
        let container_matches = plan.targets.iter().any(|t| {
            t.container_path.as_deref() == Some(origin.project_path.as_path())
                || t.container_path.as_deref() == Some(origin.container_path.as_path())
        });
        if !name_matches && !container_matches {
            continue;
        }
        origin.has_test_plan = true;
        if origin.test_plan.is_none() {
            origin.test_plan = Some(plan.name.clone());
        }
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
