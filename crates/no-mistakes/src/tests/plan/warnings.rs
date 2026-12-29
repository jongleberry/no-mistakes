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

pub(super) fn warn_unaccounted_environment(
    framework: TestFramework,
    prepared: &PreparedTestPlanRequest,
    plan: &mut TestPlan,
) {
    let source_suffixes: &[&str] = match framework {
        TestFramework::Go => &[".go"],
        TestFramework::Python => &[".py"],
        TestFramework::Java => &[".java"],
        // Symfony loads YAML as PHP language input with its own service diagnostics.
        TestFramework::Php
            if prepared
                .config
                .tests
                .php
                .framework
                .as_deref()
                .is_some_and(|name| name.eq_ignore_ascii_case("symfony")) =>
        {
            &[".php", ".yaml", ".yml"]
        }
        TestFramework::Php => &[".php"],
        _ => &[],
    };
    if !source_suffixes.is_empty() {
        // Language inputs already have import and deletion diagnostics.
        for file in plan
            .unaccounted_changed_files
            .iter()
            .filter(|path| !source_suffixes.iter().any(|suffix| path.ends_with(suffix)))
        {
            if let Some(owner) = crate::tests::lockfile_changes::native_framework(file) {
                // In aggregate plans the owning runner already diagnoses the lock.
                if owner != framework || plan.warnings.iter().any(|w| w.file == *file) {
                    continue;
                }
            }
            plan.warnings.push(Warning {
                r#type: "unaccounted-change".into(),
                file: file.clone(),
                line: None,
                message: format!("No test accounts for `{file}`. Dynamic file reads may be missing. Run the affected suite or enable fallback for unaccounted changes."),
            });
        }
    }
    if framework == TestFramework::Rails {
        // A gem can expose a different require path, so an empty plan cannot
        // rule out readers of a changed Bundler dependency.
        for file in &plan.unaccounted_changed_files {
            if std::path::Path::new(file).ends_with("Gemfile.lock") || file.ends_with(".gemspec") {
                plan.warnings.push(Warning {
                    r#type: "unaccounted-change".into(),
                    file: file.clone(),
                    line: None,
                    message: format!("No test accounts for `{file}`. Tests that load a changed gem may be missing. Run the affected suite or enable fallback for unaccounted changes."),
                });
            }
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

// One matched distribution cannot account for the rest of a grouped upgrade.
pub(super) fn account_lockfile_gaps(plan: &TestPlan, accounted: &mut HashSet<&String>) {
    for warning in plan.warnings.iter().filter(|w| lockfile_gap(w)) {
        accounted.remove(&warning.file);
    }
}

fn lockfile_gap(warning: &Warning) -> bool {
    warning.r#type == "package-dependency-untraceable"
        && crate::tests::lockfile_changes::native_framework(&warning.file).is_some()
}
