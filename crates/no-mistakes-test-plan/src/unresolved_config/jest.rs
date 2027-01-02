use super::{PlanArgs, PreparedTestPlanRequest, TestFramework, TestPlan, Warning};
use no_mistakes_core::integration_tests::types::{ConfigProject, JestGap};
use std::path::Path;

const UNRESOLVED: &str = "Jest configuration could not be resolved statically";
const IGNORED: &str = "Jest projects of a listed config are not planned";
const MISSING_ROOT_DIR: &str = "A Jest project `rootDir` names no folder";
const UNRUNNABLE: &str = "A Jest config cannot be run from the plan root";

/// The plan's fallback reason and warning for one gap of `config`. `None` for `CallbackScope`
/// and `ExportConditions`, which `append` reports without a fallback.
fn describe(gap: &JestGap, config: &str) -> Option<(&'static str, String)> {
    Some(match gap {
        JestGap::CallbackScope | JestGap::ExportConditions => return None,
        JestGap::Setting(key) => (
            UNRESOLVED,
            format!("Cannot resolve all Jest `{key}` entries. Use static configuration values to narrow test selection."),
        ),
        JestGap::Unresolved => (
            UNRESOLVED,
            "Cannot resolve all Jest projects or matchers. Use static configuration objects and literal arrays.".into(),
        ),
        JestGap::IgnoredProjects => (
            IGNORED,
            "Jest ignores the `projects` of this config because another config lists it as a project. Add it to `tests.jest.configs` to plan them.".into(),
        ),
        JestGap::MissingRootDir(value) => {
            let advice = if value.contains("<rootDir>") {
                ""
            } else {
                "; write it as `<rootDir>/...` to read it from this config's folder"
            };
            (
                MISSING_ROOT_DIR,
                format!("Jest project `rootDir` `{value}` names no folder with a file in this plan, so that project has no tests. Correct the path{advice}."),
            )
        }
        JestGap::UnrunnableFromRoot => (
            UNRUNNABLE,
            format!("Jest uses `{config}` for its own `projects` list only when it is started in that list's folder. Started at the plan root, it looks for the folder's default config instead of this file, so the printed command does not run this config's tests. Remove `projects` from it: a list that names only its own folder adds nothing."),
        ),
    })
}

pub(super) fn apply(args: &PlanArgs, prepared: &PreparedTestPlanRequest, plan: &mut TestPlan) {
    if matches!(args.framework, None | Some(TestFramework::Jest)) {
        let invalid = prepared
            .graph()
            .ok()
            .map(|graph| {
                graph
                    .jest_docblock_invalid()
                    .map(|(path, line)| (path.clone(), line))
                    .collect()
            })
            .unwrap_or_default();
        append(
            &prepared.root,
            &prepared.prepared_test_projects.jest_gaps,
            prepared
                .setup_projects(TestFramework::Jest)
                .unwrap_or_default(),
            prepared.workspace_map.has_runner_conditional_targets(),
            &invalid,
            plan,
        );
    }
}

pub fn append(
    root: &Path,
    gaps: &std::collections::BTreeMap<(std::path::PathBuf, JestGap), u32>,
    projects: &[ConfigProject],
    conditional_targets: bool,
    docblock_invalid: &std::collections::BTreeMap<std::path::PathBuf, u32>,
    plan: &mut TestPlan,
) {
    // A docblock Jest could not run keeps every conditional target. Without
    // any conditional package target the unreadable docblock warns of nothing.
    if conditional_targets {
        for (path, line) in docblock_invalid {
            plan.warnings.push(Warning {
                r#type: super::WARNING_TYPE.into(),
                file: super::super::plan::relative_path(root, path),
                line: Some(*line),
                message: "Cannot determine Jest export conditions statically: this file's `@jest-environment` docblock repeats a pragma, names an unknown environment, or has options that are not valid JSON. Planning keeps every conditional package target.".into(),
            });
        }
    }
    // A complete callback needs a scope notice, not a full-suite fallback.
    for ((path, gap), line) in gaps {
        if *gap == JestGap::CallbackScope {
            plan.warnings.push(Warning {
                r#type: "jest-callback-scope".into(),
                file: super::super::plan::relative_path(root, path),
                line: Some(*line),
                message: "Using the Jest callback’s returned settings. These can select fewer tests than Jest’s default patterns. Check the configured scope with jest --listTests.".into(),
            });
        }
    }
    // Without any conditional package target, an unreadable environment
    // cannot change which file an import resolves to, so it warns of nothing.
    for ((path, gap), line) in gaps {
        if *gap != JestGap::ExportConditions || !conditional_targets {
            continue;
        }
        plan.warnings.push(Warning {
            r#type: super::WARNING_TYPE.into(),
            file: super::super::plan::relative_path(root, path),
            line: Some(*line),
            message: "Cannot determine Jest export conditions statically. Planning keeps every conditional package target. Set `testEnvironmentOptions.customExportConditions` to a static array of strings to narrow test selection.".into(),
        });
    }
    // Keep diagnostics for strict mode. A setup list cannot load files outside
    // Jest's module extensions. Discovery gaps still apply to every change.
    let setup_only = !gaps.is_empty()
        && gaps.keys().all(|(_, gap)| match gap {
            JestGap::Setting(key) => matches!(
                key.as_str(),
                "setupFiles" | "setupFilesAfterEnv" | "globalSetup" | "globalTeardown"
            ),
            JestGap::CallbackScope | JestGap::ExportConditions => true,
            _ => false,
        });
    let advisory = setup_only
        && !projects.is_empty()
        && !plan.changed_files.is_empty()
        && !projects.iter().any(|project| {
            plan.changed_files.iter().any(|file| {
                no_mistakes_core::tests::plan_config::is_jest_module(project, Path::new(file))
            })
        });
    for reason in [UNRESOLVED, IGNORED, MISSING_ROOT_DIR, UNRUNNABLE] {
        super::runner_warnings::push_runner_warnings(
            root,
            gaps.iter().filter_map(|((path, gap), line)| {
                let config = super::super::plan::relative_path(root, path);
                let (found, message) = describe(gap, &config)?;
                (found == reason).then_some((path.as_path(), *line, message))
            }),
            (!advisory).then_some(reason),
            plan,
        );
    }
    for pattern in projects
        .iter()
        .flat_map(|project| &project.matcher_warnings)
    {
        plan.warnings.push(Warning {
            r#type: "jest-invalid-pattern".into(),
            file: super::super::plan::relative_path(root, &pattern.path),
            line: None,
            message: format!(
                "Skipped unsupported Jest {} pattern `{}`. Test selection may be incomplete.",
                pattern.property,
                pattern.expression.escape_debug(),
            ),
        });
    }
}
