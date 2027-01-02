use super::{generate_plan_with_prepared_inner, PlanArgs, Result, TestPlan};
use no_mistakes_core::codebase::rules::path_filter::GlobMatcher;
use no_mistakes_core::tests::{
    push_unique_warnings, targets_directory as directory, TestFramework, Warning,
};
use std::path::Path;

pub fn generate_plan_with_prepared(
    args: &PlanArgs,
    prepared: &crate::prepared_plan::PreparedTestPlanRequest,
    timing: Option<&mut crate::timing::TimingTracker>,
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
    no_mistakes_core::perf_trace::trace("tests_plan.assemble", || {
        // Union and direct-owner plans bypass grouped framework warnings.
        let bypass = args.framework.is_none()
            || (args.direct_test_owner && args.framework == Some(TestFramework::Dotnet));
        if let Some(facts) = prepared.dotnet_facts().filter(|_| bypass) {
            plan.warnings.extend(super::dotnet_warnings::evaluation(
                &prepared.root,
                prepared.source_store(),
                facts,
                args.warning_files(),
            ));
        }
        plan.changed_files = prepared.changed_file_inventory();
        plan.inventory = Some(prepared.plan_inventory());
        append_unique_warnings(&mut plan.warnings, prepared.inventory_warnings());
        append_unique_warnings(
            &mut plan.warnings,
            prepared.source_store().auto_import_warnings(),
        );
        append_unique_warnings(&mut plan.warnings, &prepared.skipped_warnings());
        append_unique_warnings(&mut plan.warnings, &prepared.collected.unknown_files);
        append_unique_warnings(&mut plan.warnings, &prepared.queue_warnings());
    });
    if let (None, Some(input)) = (
        args.framework,
        prepared.changes_input().filter(|input| input.has_work()),
    ) {
        super::changes::apply_union(prepared, input, &mut plan)?;
    }
    no_mistakes_core::perf_trace::trace("tests_plan.assemble", || -> Result<()> {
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
        prepared.attribute_links(&mut plan);
        let total = super::threshold::total(&prepared.output, prepared, &plan, cargo_view.as_ref());
        if !prepared
            .output
            .exceeded(super::threshold::selected_file_count(&plan), total)
        {
            super::unaccounted::apply(args, prepared, &mut plan, cargo_view.as_ref())?;
        }
        // A package pick explains a run but does not prove dependency coverage.
        // Keep it out of the accounting that decides whether to widen the plan.
        plan.attribute_cargo_fallback();
        crate::unresolved_config::apply(args, prepared, &mut plan)?;
        if let Some(framework) = args.framework {
            warn_about_truncation(&mut plan, framework);
        }
        for test in &mut plan.selected_tests {
            let path =
                no_mistakes_core::config::resolve(&prepared.root, Path::new(&test.test_file));
            if prepared.is_native_support(&path) {
                test.kind = Some(no_mistakes_core::tests::SelectedTestKind::Support);
            }
        }
        if !args.entrypoints.is_empty() {
            use crate::entrypoint_diagnostics::SymbolScope;
            let scope = if args.framework.is_some() {
                SymbolScope::Framework
            } else if args.include_symbols && prepared.graph_is_initialized() {
                SymbolScope::Graph(prepared.graph()?)
            } else {
                SymbolScope::Disabled
            };
            let warnings = crate::entrypoint_diagnostics::warnings(
                &prepared.root,
                &args.entrypoints,
                &args.entrypoint_symbols,
                scope,
                args.base.as_deref(),
            )?;
            append_unique_warnings(&mut plan.warnings, &warnings);
        }
        // Last, because the steps above can be the first to build the graph.
        let python_warnings = crate::python_warnings::python_warnings(prepared, args.framework);
        append_unique_warnings(&mut plan.warnings, &python_warnings);
        let unread = super::unread_sources::for_plan(args, prepared, &plan);
        plan.warnings.extend(unread);
        super::unconfigured_runner::apply(args, prepared, &mut plan);
        resolve_kotlin_tasks(prepared, &mut plan);
        super::threshold::compact(&prepared.output, &mut plan, total);
        super::warnings::warn_unconfigured_swift_tests(args, prepared, &mut plan)?;
        apply_directory_plan(prepared, &mut plan);
        super::size_comment::finish_prepared(&prepared.output, prepared, &mut plan, args)?;
        Ok(())
    })?;
    Ok(plan)
}

fn apply_directory_plan(
    prepared: &crate::prepared_plan::PreparedTestPlanRequest,
    plan: &mut TestPlan,
) {
    let directories = &prepared.config.tests.vitest.working_directories;
    if !directories.is_empty() {
        for test in &mut plan.selected_tests {
            directory::apply_directory(&prepared.root, &mut test.targets, directories);
        }
    }
}

fn append_unique_warnings(target: &mut Vec<Warning>, extra: &[Warning]) {
    push_unique_warnings(target, extra.iter().cloned());
}

fn retain_include_glob(plan: &mut TestPlan, matcher: &GlobMatcher) {
    plan.selected_tests
        .retain(|test| matcher.is_match(&test.test_file));
    for group in &mut plan.groups {
        group.selected.retain(|file| matcher.is_match(file));
    }
}

// Include the framework because impacted-checks deduplicates warnings across plans.
fn warn_about_truncation(plan: &mut TestPlan, framework: TestFramework) {
    let name = crate::configured_plan::framework_name(framework);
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
    prepared: &crate::prepared_plan::PreparedTestPlanRequest,
    plan: &mut TestPlan,
) {
    let sources = prepared.source_store();
    let mut tasks = no_mistakes_core::codebase::test_discovery::KotlinTasks::default();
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

#[cfg(test)]
#[path = "changed_inventory_tests.rs"]
mod tests;
