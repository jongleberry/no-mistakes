use super::{warning_key, TestPlan, Warning, WarningKey};
use crate::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::tests::TestFramework;
use std::collections::HashSet;

#[path = "warnings_php.rs"]
mod php;
#[path = "resource_warnings.rs"]
pub(crate) mod resource_warnings;

fn warn(kind: &str, file: &str, message: String) -> Warning {
    Warning {
        r#type: kind.into(),
        file: file.to_owned(),
        line: None,
        message,
    }
}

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
) -> anyhow::Result<()> {
    let source_suffixes: &[&str] = match framework {
        TestFramework::Go => &[".go"],
        TestFramework::Python => &[".py"],
        TestFramework::Java => &[".java"],
        TestFramework::Php => &[".php"],
        _ => &[],
    };
    if !source_suffixes.is_empty() {
        let php = (framework == TestFramework::Php)
            .then(|| php::php_test_data(prepared))
            .transpose()?;
        // Language inputs already have import and deletion diagnostics.
        for file in plan
            .unaccounted_changed_files
            .iter()
            .filter(|path| !source_suffixes.iter().any(|suffix| path.ends_with(suffix)))
        {
            if no_mistakes_core::tests::lockfile_changes::native_framework(file).is_some()
                && plan.warnings.iter().any(|w| w.file == *file)
            {
                continue;
            }
            if let Some(in_scope) = &php {
                if !in_scope(file)? {
                    continue;
                }
            }
            plan.warnings.push(warn(
                "unaccounted-change",
                file,
                format!("No test accounts for `{file}`. Dynamic file reads may be missing. Run the affected suite or enable fallback for unaccounted changes."),
            ));
        }
    }
    if framework == TestFramework::Rails {
        // A gem can expose a different require path, so an empty plan cannot
        // rule out readers of a changed Bundler dependency.
        for file in &plan.unaccounted_changed_files {
            if std::path::Path::new(file).ends_with("Gemfile.lock") || file.ends_with(".gemspec") {
                plan.warnings.push(warn(
                    "unaccounted-change",
                    file,
                    format!("No test accounts for `{file}`. Tests that load a changed gem may be missing. Run the affected suite or enable fallback for unaccounted changes."),
                ));
            }
        }
    }
    if !crate::prepared_plan::javascript_dependency_framework(Some(framework)) {
        return Ok(());
    }
    for file in &plan.unaccounted_changed_files {
        if matches!(framework, TestFramework::Vitest | TestFramework::Bun)
            && matches!(
                file.as_str(),
                ".env" | ".env.local" | ".env.test" | ".env.test.local"
            )
        {
            plan.warnings.push(warn(
                "runner-environment-unaccounted",
                file,
                format!("No test accounts for `{file}`. The runner may load it before tests start. Run the affected suite or enable fallback for unaccounted changes."),
            ));
            continue;
        }
        let input = if file.ends_with(".prisma") {
            "Prisma schema"
        } else if file.ends_with(".sql") && file.split('/').any(|part| part == "migrations") {
            "SQL migration"
        } else if file.ends_with(".sql") {
            let Some(input) = prepared.unaccounted_sql_input(file) else {
                continue;
            };
            input
        } else if file.ends_with("package.json")
            && prepared
                .package_manifest_analysis
                .changed_test_scripts
                .contains(file)
        {
            "package test script (`scripts.test`)"
        } else {
            continue;
        };
        let runner = no_mistakes_core::tests::plan_config::framework_name(framework);
        plan.warnings.push(warn(
            "unaccounted-change",
            file,
            format!("No test accounts for the changed {input} in `{file}`. Set paths and targets in `testPlan.{runner}.fullSuiteTriggers` to select the affected test projects."),
        ));
    }
    Ok(())
}

pub(super) fn warn_unconfigured_swift_tests(
    args: &no_mistakes_core::tests::PlanArgs,
    prepared: &PreparedTestPlanRequest,
    plan: &mut TestPlan,
) -> anyhow::Result<()> {
    if args.framework != Some(TestFramework::Swift) {
        return Ok(());
    }
    let discovered = crate::configured_plan::discover_framework_tests_from_prepared(
        args,
        TestFramework::Swift,
        prepared,
    )?;
    if discovered.unconfigured_swift_tests.is_empty() {
        return Ok(());
    }
    let extra = discovered.unconfigured_swift_tests.iter().filter_map(|entry| {
        let rel = no_mistakes_core::tests::plan::relative_path(&prepared.root, &entry.path);
        let changed = plan.changed_files.contains(&rel);
        if !plan.fallback_triggered && !changed {
            return None;
        }
        let prefix = if plan.fallback_triggered && !changed {
            "Fallback skipped"
        } else {
            "Skipped"
        };
        let message = match &entry.package_root {
            Some(package_root) => {
                let pkg = no_mistakes_core::tests::plan::relative_path(&prepared.root, package_root);
                let pkg = if pkg.is_empty() { "." } else { pkg.as_str() };
                format!("{prefix} `{rel}` because it sits under Swift package `{pkg}` but belongs to no test target. Add a test target to its manifest, or configure its package, Xcode container, or test glob in `tests.swift.packages`, `tests.swift.xcode`, or `tests.swift.projects`.")
            }
            None => format!("{prefix} `{rel}` because it belongs to no configured Swift package or project. Add its package, Xcode container, or test glob to `tests.swift.packages`, `tests.swift.xcode`, or `tests.swift.projects`."),
        };
        Some(warn("unconfigured-swift-test", &rel, message))
    });
    no_mistakes_core::tests::push_unique_warnings(&mut plan.warnings, extra);
    Ok(())
}

// One matched distribution cannot account for the rest of a grouped upgrade.
pub(super) fn account_lockfile_gaps(plan: &TestPlan, accounted: &mut HashSet<&String>) {
    for warning in plan.warnings.iter().filter(|w| lockfile_gap(w)) {
        accounted.remove(&warning.file);
    }
}

fn lockfile_gap(warning: &Warning) -> bool {
    warning.r#type == "package-dependency-untraceable"
        && no_mistakes_core::tests::lockfile_changes::native_framework(&warning.file).is_some()
}
