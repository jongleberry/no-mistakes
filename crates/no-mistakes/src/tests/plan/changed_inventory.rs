use super::{generate_plan_with_prepared_inner, PlanArgs, Result, TestPlan};
use crate::codebase::rules::path_filter::GlobMatcher;
use crate::tests::{push_unique_warnings, SelectedTest, Warning};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(crate) fn generate_plan_with_prepared(
    args: &PlanArgs,
    prepared: &crate::tests::prepared_plan::PreparedTestPlanRequest,
    timing: Option<&mut crate::impacted_checks::timing::TimingTracker>,
) -> Result<TestPlan> {
    let include_glob = if args.framework.is_none() || args.direct_test_owner {
        &args.include_glob[..]
    } else {
        &[]
    };
    let matcher = GlobMatcher::new(include_glob, "includeGlob")?;
    let mut cargo_view = None;
    let mut plan =
        generate_plan_with_prepared_inner(args, prepared, &matcher, &mut cargo_view, timing)?;
    crate::perf_trace::trace("tests_plan.assemble", || {
        // Union and direct-owner plans bypass grouped framework warnings.
        if args.framework.is_none()
            || (args.direct_test_owner
                && args.framework == Some(crate::tests::TestFramework::Dotnet))
        {
            if let Some(facts) = prepared.dotnet_facts() {
                plan.warnings.extend(super::dotnet_warnings::evaluation(
                    &prepared.root,
                    prepared.source_store(),
                    facts,
                ));
            }
        }
        plan.changed_files = prepared.changed_file_inventory();
        plan.inventory = Some(prepared.plan_inventory());
        append_unique_warnings(&mut plan.warnings, prepared.inventory_warnings());
        append_unique_warnings(&mut plan.warnings, &prepared.skipped_warnings());
        append_unique_warnings(&mut plan.warnings, &prepared.collected.unknown_files);
        append_unique_warnings(&mut plan.warnings, &prepared.queue_glob_warnings());
    });
    if let (None, Some(input)) = (
        args.framework,
        prepared.changes_input().filter(|input| input.has_work()),
    ) {
        super::changes::apply_union(prepared, input, &mut plan)?;
    }
    crate::perf_trace::trace("tests_plan.assemble", || -> Result<()> {
        if prepared.graph_is_initialized() {
            super::launch_warnings::graph_warnings(prepared, args, &mut plan)?;
        }
        // Configured framework plans apply this filter while discovering tests so
        // their groups, limits, fallback, and targets use the requested slice.
        // Keep the established post-selection behavior for generic and direct-owner
        // plans, which intentionally bypass configured framework policy.
        if !matcher.is_empty() {
            retain_include_glob(&mut plan, &matcher);
        }
        let total = prepared.output.total(prepared, &plan, cargo_view.as_ref());
        if !prepared.output.exceeded(plan.selected_tests.len(), total) {
            super::unaccounted::apply(args, prepared, &mut plan, cargo_view)?;
        }
        super::super::unresolved_config::apply(args, prepared, &mut plan)?;
        if let Some(framework) = args.framework {
            warn_about_truncation(&mut plan, framework);
        }
        for test in &mut plan.selected_tests {
            let path = crate::config::resolve(&prepared.root, Path::new(&test.test_file));
            if prepared.is_native_support(&path) {
                test.kind = Some(crate::tests::SelectedTestKind::Support);
            }
        }
        if !args.entrypoints.is_empty() {
            use crate::tests::entrypoint_diagnostics::SymbolScope;
            let scope = if args.framework.is_some() {
                SymbolScope::Framework
            } else if args.include_symbols && prepared.graph_is_initialized() {
                SymbolScope::Graph(prepared.graph()?)
            } else {
                SymbolScope::Disabled
            };
            let warnings = crate::tests::entrypoint_diagnostics::warnings(
                &prepared.root,
                &args.entrypoints,
                &args.entrypoint_symbols,
                scope,
                args.base.as_deref(),
            )?;
            append_unique_warnings(&mut plan.warnings, &warnings);
        }
        // Last, because the steps above can be the first to build the graph.
        append_unique_warnings(
            &mut plan.warnings,
            &prepared.python_warnings(args.framework),
        );
        let unread = super::unread_sources::for_plan(args, prepared, &plan);
        plan.warnings.extend(unread);
        prepared.output.compact(&mut plan, total);
        resolve_kotlin_tasks(prepared, &mut plan);
        for test in &mut plan.selected_tests {
            crate::tests::targets::directory::apply_directory(
                &prepared.root,
                &mut test.targets,
                &prepared.config.tests.vitest.working_directories,
            );
        }
        plan.finish(args.include_comment, &prepared.config.tests.swift.packages);
        prepared.apply_native_filters(&mut plan);
        Ok(())
    })?;
    Ok(plan)
}

fn append_unique_warnings(target: &mut Vec<Warning>, extra: &[Warning]) {
    push_unique_warnings(target, extra.iter().cloned());
}

/// Key `selected_map` with native OS path semantics so distinct Unix backslash filenames stay separate.
pub(crate) fn merge_selected_by_test_file(
    root: &Path,
    selected_map: &mut HashMap<PathBuf, SelectedTest>,
    candidate: &SelectedTest,
) {
    selected_map
        .entry(crate::config::resolve(
            root,
            Path::new(&candidate.test_file),
        ))
        .and_modify(|existing| {
            crate::tests::configured_plan_candidates::merge_selected(existing, candidate);
        })
        .or_insert_with(|| candidate.clone());
}

fn retain_include_glob(plan: &mut TestPlan, matcher: &GlobMatcher) {
    plan.selected_tests
        .retain(|test| matcher.is_match(&test.test_file));
    for group in &mut plan.groups {
        group.selected.retain(|file| matcher.is_match(file));
    }
}

// Include the framework because impacted-checks deduplicates warnings across plans.
fn warn_about_truncation(plan: &mut TestPlan, framework: crate::tests::TestFramework) {
    let name = crate::tests::configured_plan::framework_name(framework);
    for (index, group) in plan.groups.iter().enumerate() {
        if let Some(cut) = &group.truncation {
            plan.warnings.push(Warning {
                r#type: "test-plan-group-truncated".into(),
                file: format!("{name}.groups[{index}]"),
                line: None,
                message: format!(
                    "The {} group selected {} of {} eligible tests. Raise or remove the group or plan limit to include them all.",
                    group.r#type, cut.selected_count, cut.candidate_count
                ),
            });
        }
    }
}

fn resolve_kotlin_tasks(
    prepared: &crate::tests::prepared_plan::PreparedTestPlanRequest,
    plan: &mut TestPlan,
) {
    let sources = prepared.source_store();
    let mut tasks = no_mistakes::codebase::test_discovery::KotlinTasks::default();
    for test in &mut plan.selected_tests {
        for target in test.targets.iter_mut().filter(|t| t.runner == "kotlin") {
            if let Some(message) = tasks.resolve(&prepared.root, sources, &test.test_file, target) {
                plan.warnings.push(Warning {
                    r#type: "kotlin-task-unresolved".into(),
                    file: test.test_file.clone(),
                    line: None,
                    message,
                });
            }
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests {
    use super::*;

    #[test]
    fn append_unique_warnings_skips_duplicates_and_appends_new() {
        let existing = Warning {
            r#type: "project-include-empty".into(),
            message: "first project".into(),
            file: ".no-mistakes.yml".into(),
            line: None,
        };
        let same_type_other_project = Warning {
            r#type: "project-include-empty".into(),
            message: "second project".into(),
            file: ".no-mistakes.yml".into(),
            line: None,
        };
        let mut target = vec![existing.clone()];
        append_unique_warnings(&mut target, &[existing, same_type_other_project]);
        assert_eq!(target.len(), 2);
        assert_eq!(target[1].message, "second project");
    }
}
