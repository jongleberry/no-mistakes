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
            .then(|| php_test_data(prepared))
            .transpose()?;
        // Language inputs already have import and deletion diagnostics.
        for file in plan
            .unaccounted_changed_files
            .iter()
            .filter(|path| !source_suffixes.iter().any(|suffix| path.ends_with(suffix)))
        {
            if crate::tests::lockfile_changes::native_framework(file).is_some()
                && plan.warnings.iter().any(|w| w.file == *file)
            {
                continue;
            }
            if let Some(in_scope) = &php {
                if !in_scope(file)? {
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
    if !crate::tests::prepared_plan::javascript_dependency_framework(Some(framework)) {
        return Ok(());
    }
    for file in &plan.unaccounted_changed_files {
        if matches!(framework, TestFramework::Vitest | TestFramework::Bun)
            && matches!(
                file.as_str(),
                ".env" | ".env.local" | ".env.test" | ".env.test.local"
            )
        {
            plan.warnings.push(Warning {
                r#type: "runner-environment-unaccounted".into(),
                file: file.clone(),
                line: None,
                message: format!("No test accounts for `{file}`. The runner may load it before tests start. Run the affected suite or enable fallback for unaccounted changes."),
            });
            continue;
        }
        let input = if file.ends_with(".prisma") {
            "Prisma schema"
        } else if file.ends_with(".sql") && file.split('/').any(|part| part == "migrations") {
            "SQL migration"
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
        let runner = crate::tests::configured_plan::environment::framework_name(framework);
        plan.warnings.push(Warning {
            r#type: "unaccounted-change".into(),
            file: file.clone(),
            line: None,
            message: format!("No test accounts for the changed {input} in `{file}`. Set paths and targets in `testPlan.{runner}.fullSuiteTriggers` to select the affected test projects."),
        });
    }
    Ok(())
}

fn php_test_data(
    prepared: &PreparedTestPlanRequest,
) -> anyhow::Result<impl Fn(&str) -> anyhow::Result<bool> + '_> {
    use super::{EdgeKind, NodeId};
    use crate::tests::configured_plan::{compile_globset, environment::configured_environment};

    let php = &prepared.config.tests.php;
    // PHP also discovers *Test.php beside production code. A sibling data
    // file may be read dynamically, but proximity cannot identify its reader.
    let test_dirs: HashSet<_> = prepared
        .discover_tests(TestFramework::Php)?
        .tests
        .iter()
        .filter_map(|test| test.parent().map(ToOwned::to_owned))
        .collect();
    let roots = crate::codebase::lang_frontends::configured_roots(&prepared.root, &php.apps);
    let env = configured_environment(prepared.args(), TestFramework::Php, &prepared.config)?;
    let include = compile_globset(&env.include)?;
    Ok(move |file: &str| {
        let path = no_mistakes_invocation::RepoPath::resolve_os_path(&prepared.root, file);
        let in_tests = roots
            .iter()
            .filter_map(|root| path.strip_prefix(root).ok())
            .any(|relative| {
                relative
                    .components()
                    .any(|part| part.as_os_str() == "tests")
            });
        if !in_tests
            && !path.parent().is_some_and(|dir| test_dirs.contains(dir))
            && !include.as_ref().is_some_and(|set| set.is_match(file))
        {
            return Ok(false);
        }
        if !php
            .framework
            .as_deref()
            .is_some_and(|name| name.eq_ignore_ascii_case("symfony"))
            || !file.ends_with(".yaml") && !file.ends_with(".yml")
        {
            return Ok(true);
        }
        // A service import can point into the test tree. Only the container
        // loader adds PHP use edges between YAML files, even for nested imports.
        let imported = prepared
            .graph()?
            .dependents_of_node(&NodeId::file(&path))
            .into_iter()
            .flatten()
            .any(|(reader, kind)| {
                *kind == EdgeKind::PhpUse
                    && reader.as_file().is_some_and(|source| {
                        matches!(
                            source.extension().and_then(|ext| ext.to_str()),
                            Some("yaml" | "yml")
                        )
                    })
            });
        Ok(!imported
            && !roots.iter().any(|root| {
                let config = no_mistakes_invocation::RepoPath::resolve_os_path(root, "config");
                path.parent() == Some(config.as_path())
                    && matches!(
                        path.file_name().and_then(|name| name.to_str()),
                        Some(
                            "services.yaml"
                                | "services.yml"
                                | "services_test.yaml"
                                | "services_test.yml"
                        )
                    )
            }))
    })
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
