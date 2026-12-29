use super::{warning_key, TestPlan, Warning, WarningKey};
use crate::tests::prepared_plan::PreparedTestPlanRequest;
use crate::tests::TestFramework;
use std::collections::HashSet;

pub(super) fn extend_analysis_warnings(
    prepared: &PreparedTestPlanRequest,
    warnings: &mut Vec<Warning>,
    warnings_seen: &mut HashSet<WarningKey>,
) {
    for warning in prepared
        .lockfile_analysis
        .warnings
        .iter()
        .chain(prepared.package_manifest_analysis.warnings.iter())
        .chain(prepared.swift_resolved_analysis.warnings.iter())
        .chain(prepared.swift_manifest_analysis.warnings.iter())
        .chain(prepared.dotnet_dependency_analysis.warnings.iter())
    {
        if warnings_seen.insert(warning_key(warning)) {
            warnings.push(warning.clone());
        }
    }
}

pub(super) fn warn_unaccounted_environment(framework: TestFramework, plan: &mut TestPlan) {
    let source_suffix = match framework {
        TestFramework::Go => Some(".go"),
        TestFramework::Python => Some(".py"),
        TestFramework::Java => Some(".java"),
        TestFramework::Php => Some(".php"),
        _ => None,
    };
    if let Some(suffix) = source_suffix {
        // Language inputs already have import and deletion diagnostics.
        for file in plan
            .unaccounted_changed_files
            .iter()
            .filter(|path| !path.ends_with(suffix))
        {
            plan.warnings.push(Warning {
                r#type: "unaccounted-change".into(),
                file: file.clone(),
                line: None,
                message: format!("No test accounts for `{file}`. Dynamic file reads may be missing. Run the affected suite or enable fallback for unaccounted changes."),
            });
        }
    }
    if !matches!(framework, TestFramework::Vitest | TestFramework::Bun) {
        return;
    }
    for file in &plan.unaccounted_changed_files {
        if matches!(
            file.as_str(),
            ".env" | ".env.local" | ".env.test" | ".env.test.local"
        ) {
            plan.warnings.push(Warning {
                r#type: "runner-environment-unaccounted".into(),
                file: file.clone(),
                line: None,
                message: format!("No test accounts for `{file}`. The runner may load it before tests start. Run the affected suite or enable fallback for unaccounted changes."),
            });
        }
    }
}
