use super::types::{
    ParsedXcodeTestPlan, SwiftXcodeDiagnostic, TestPlanContainer, XcodeTestPlanTarget,
};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTestPlan {
    #[serde(default)]
    test_targets: Vec<RawTestTarget>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTestTarget {
    #[serde(default = "default_true")]
    enabled: bool,
    #[serde(default)]
    skipped_tests: Vec<String>,
    #[serde(default)]
    selected_tests: Vec<String>,
    target: RawTargetRef,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawTargetRef {
    #[serde(default)]
    container_path: Option<String>,
    #[serde(default)]
    identifier: Option<String>,
    #[serde(default)]
    name: String,
}

fn default_true() -> bool {
    true
}

pub(super) fn parse_test_plan(
    plan_path: &Path,
    sources: Option<&SourceStore>,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> Option<ParsedXcodeTestPlan> {
    let Some(source) = SourceStore::read_optional(sources, plan_path) else {
        diagnostics.push(SwiftXcodeDiagnostic {
            path: plan_path.to_path_buf(),
            message: "Cannot read configured `.xctestplan` file".to_string(),
        });
        return None;
    };
    parse_test_plan_source(plan_path, &source, diagnostics)
}

pub(super) fn parse_test_plan_source(
    plan_path: &Path,
    source: &str,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> Option<ParsedXcodeTestPlan> {
    let raw: RawTestPlan = match serde_json::from_str(source) {
        Ok(parsed) => parsed,
        Err(error) => {
            diagnostics.push(SwiftXcodeDiagnostic {
                path: plan_path.to_path_buf(),
                message: format!("Malformed `.xctestplan` JSON: {error}"),
            });
            return None;
        }
    };
    let plan_dir = plan_path.parent().unwrap_or(plan_path);
    let name = plan_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
        .to_string();
    let targets = raw
        .test_targets
        .into_iter()
        .filter_map(|entry| {
            if entry.target.name.trim().is_empty() {
                diagnostics.push(SwiftXcodeDiagnostic {
                    path: plan_path.to_path_buf(),
                    message: "`.xctestplan` target entry has an empty target name".to_string(),
                });
                return None;
            }
            let container_path = match entry.target.container_path.as_deref() {
                None => TestPlanContainer::Absent,
                Some(raw_path) => {
                    match resolve_container_path(plan_dir, raw_path, plan_path, diagnostics) {
                        Some(path) => TestPlanContainer::Resolved(path),
                        None => TestPlanContainer::Unresolved,
                    }
                }
            };
            Some(XcodeTestPlanTarget {
                container_path,
                name: entry.target.name,
                identifier: entry.target.identifier,
                enabled: entry.enabled,
                skipped_tests: entry.skipped_tests,
                selected_tests: entry.selected_tests,
            })
        })
        .collect();
    Some(ParsedXcodeTestPlan {
        path: plan_path.to_path_buf(),
        name,
        targets,
    })
}

fn resolve_container_path(
    base_dir: &Path,
    raw: &str,
    plan_path: &Path,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if let Some(rel) = trimmed.strip_prefix("container:") {
        return Some(normalize_path(&base_dir.join(rel)));
    }
    if let Some(rel) = trimmed.strip_prefix("group:") {
        return Some(normalize_path(&base_dir.join(rel)));
    }
    if !trimmed.contains(':') {
        return Some(normalize_path(&base_dir.join(trimmed)));
    }
    diagnostics.push(SwiftXcodeDiagnostic {
        path: plan_path.to_path_buf(),
        message: format!("Unsupported `.xctestplan` containerPath `{trimmed}`"),
    });
    None
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
