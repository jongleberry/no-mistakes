use super::test_plan_filter::parse_target_filter;
use super::types::{
    ParsedXcodeTestPlan, SwiftXcodeDiagnostic, TestPlanContainer, XcodeTestPlanTarget,
};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use serde::Deserialize;
use std::path::Path;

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
    selected_tests: Option<Vec<String>>,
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
    let source = match SourceStore::read_prepared_or_open(sources, plan_path) {
        Ok(source) => source,
        Err(error) => {
            diagnostics.push(SwiftXcodeDiagnostic {
                path: plan_path.to_path_buf(),
                message: format!("Cannot read configured `.xctestplan` file: {error}"),
            });
            return None;
        }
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
    let mut has_incomplete_entry = false;
    let targets = raw
        .test_targets
        .into_iter()
        .filter_map(|entry| {
            if entry.target.name.trim().is_empty() {
                has_incomplete_entry = true;
                diagnostics.push(SwiftXcodeDiagnostic {
                    path: plan_path.to_path_buf(),
                    message: "`.xctestplan` target entry has an empty target name".to_string(),
                });
                return None;
            }
            let container_path = match entry.target.container_path.as_deref() {
                None => TestPlanContainer::Absent,
                Some(raw_path) => {
                    let resolved =
                        resolve_container_path(plan_dir, raw_path, plan_path, diagnostics);
                    if matches!(resolved, TestPlanContainer::Unresolved) {
                        has_incomplete_entry = true;
                    }
                    resolved
                }
            };
            let filter = parse_target_filter(
                plan_path,
                &entry.target.name,
                entry.selected_tests.as_deref(),
                &entry.skipped_tests,
                diagnostics,
            );
            Some(XcodeTestPlanTarget {
                container_path,
                name: entry.target.name,
                identifier: entry.target.identifier,
                enabled: entry.enabled,
                filter,
            })
        })
        .collect();
    Some(ParsedXcodeTestPlan {
        path: plan_path.to_path_buf(),
        name,
        targets,
        has_incomplete_entry,
    })
}

fn resolve_container_path(
    plan_dir: &Path,
    raw: &str,
    plan_path: &Path,
    diagnostics: &mut Vec<SwiftXcodeDiagnostic>,
) -> TestPlanContainer {
    let trimmed = raw.trim();
    if let Some(rel) = trimmed.strip_prefix("container:") {
        return TestPlanContainer::ContainerRelative(rel.to_string());
    }
    if let Some(rel) = trimmed.strip_prefix("group:") {
        return TestPlanContainer::PlanRelative(normalize_path(&plan_dir.join(rel)));
    }
    if !trimmed.contains(':') {
        return TestPlanContainer::PlanRelative(normalize_path(&plan_dir.join(trimmed)));
    }
    diagnostics.push(SwiftXcodeDiagnostic {
        path: plan_path.to_path_buf(),
        message: format!("Unsupported `.xctestplan` containerPath `{trimmed}`"),
    });
    TestPlanContainer::Unresolved
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
