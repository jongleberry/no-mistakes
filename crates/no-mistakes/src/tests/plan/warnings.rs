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
    let symfony = framework == TestFramework::Php
        && prepared
            .config
            .tests
            .php
            .framework
            .as_deref()
            .is_some_and(|name| name.eq_ignore_ascii_case("symfony"));
    let source_suffixes: &[&str] = match framework {
        TestFramework::Go => &[".go"],
        TestFramework::Python => &[".py"],
        TestFramework::Java => &[".java"],
        TestFramework::Php => &[".php"],
        _ => &[],
    };
    if !source_suffixes.is_empty() {
        // Language inputs already have import and deletion diagnostics. In
        // Symfony only service containers and their YAML imports do.
        let unaccounted_yaml = plan
            .unaccounted_changed_files
            .iter()
            .any(|path| super::symfony::yaml(std::path::Path::new(path)));
        let service_files = if symfony && unaccounted_yaml {
            prepared
                .graph()
                .ok()
                .map(|graph| super::symfony::service_container_files(graph, prepared))
                .unwrap_or_default()
        } else {
            HashSet::new()
        };
        for file in plan
            .unaccounted_changed_files
            .iter()
            .filter(|path| !source_suffixes.iter().any(|suffix| path.ends_with(suffix)))
            .filter(|path| !service_files.contains(*path))
        {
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
