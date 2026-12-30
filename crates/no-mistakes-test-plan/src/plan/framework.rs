use super::{
    changes, global_config, warning_key, HashSet, Path, PlanArgs, Result, TestPlan, WarningKey,
};
use no_mistakes_core::perf_trace::trace;
use no_mistakes_core::tests::configured_plan::{
    discover_framework_tests_from_prepared, generate_configured_plan_with_prepared,
    generate_direct_test_owner_plan_with_prepared, CargoPlanView, ConfiguredPlanInputs,
};
use no_mistakes_core::tests::lockfile_changes;
use no_mistakes_core::tests::prepared_plan::{
    javascript_dependency_framework, PreparedTestPlanRequest,
};
use no_mistakes_core::tests::timing::TimingTracker;
use no_mistakes_core::tests::TestFramework;
mod junit;
pub(super) fn generate_framework_plan(
    args: &PlanArgs,
    prepared: &PreparedTestPlanRequest,
    framework: TestFramework,
    cargo_view: &mut Option<CargoPlanView>,
    timing: Option<&mut TimingTracker>,
) -> Result<TestPlan> {
    let (root, config, collected) = (&prepared.root, &prepared.config, &prepared.collected);
    let changed_files = prepared.planning_changed_files(Some(framework));
    let deleted_files = &collected.deleted;
    let lockfile_analysis = &prepared.lockfile_analysis;
    if args.direct_test_owner {
        return generate_direct_test_owner_plan_with_prepared(framework, prepared);
    }
    // Configuration triggers still require the effective global fallback opt-in.
    let javascript_dependencies = javascript_dependency_framework(Some(framework));
    let accepts = |file: &str| lockfile_changes::applies(file, Some(framework));
    let forced_fallback = trace("tests_plan.fallback", || {
        prepared
            .framework_config_trigger(framework)
            .or_else(|| {
                global_config::excluding_v2_config(
                    root,
                    &collected.files,
                    Some(framework),
                    prepared,
                )
            })
            .or_else(|| {
                let warning = lockfile_analysis.warnings.iter().find(|w| {
                    lockfile_changes::native_framework(&w.file).is_none() && accepts(&w.file)
                })?;
                Some((
                    warning.message.clone(),
                    no_mistakes_core::config::resolve(root, Path::new(&warning.file)),
                ))
            })
            .or_else(|| {
                javascript_dependencies
                    .then(|| {
                        prepared
                            .package_manifest_analysis
                            .fallback_trigger()
                            .cloned()
                    })
                    .flatten()
            })
            .or_else(|| {
                (framework == TestFramework::Swift
                    && prepared.swift_resolved_analysis.fallback_triggered)
                    .then(|| prepared.swift_resolved_analysis.warnings.first())
                    .flatten()
                    .map(|warning| {
                        (
                            warning.message.clone(),
                            no_mistakes_core::config::resolve(root, Path::new(&warning.file)),
                        )
                    })
            })
            .or_else(|| {
                (framework == TestFramework::Swift
                    && prepared.swift_manifest_analysis.fallback_triggered)
                    .then(|| {
                        let warning = prepared
                            .swift_manifest_analysis
                            .warnings
                            .first()
                            .expect("fallback warning");
                        (
                            warning.message.clone(),
                            no_mistakes_core::config::resolve(root, Path::new(&warning.file)),
                        )
                    })
            })
            .or_else(|| {
                (framework == TestFramework::Dotnet
                    && prepared.dotnet_dependency_analysis.fallback_triggered)
                    .then(|| {
                        let warning = prepared
                            .dotnet_dependency_analysis
                            .warnings
                            .first()
                            .expect(".NET dependency fallback warning");
                        (
                            warning.message.clone(),
                            no_mistakes_core::config::resolve(root, Path::new(&warning.file)),
                        )
                    })
            })
    });
    let tests = trace("tests_plan.discovery", || {
        discover_framework_tests_from_prepared(args, framework, prepared)
    })?;
    let packages = prepared.framework_packages(framework);
    let mut plan = generate_configured_plan_with_prepared(
        ConfiguredPlanInputs {
            args,
            framework,
            root,
            config,
            changed_files: &changed_files,
            deleted_files,
            diff_files: &collected.diff_files,
            lockfile_changed_packages: &packages,
            workspace_map: &prepared.workspace_map,
            forced_fallback,
            discovered_tests: &tests,
            prepared,
            timing,
        },
        cargo_view,
    )?;
    junit::warn(
        prepared,
        framework,
        &changed_files,
        &tests,
        &mut plan.warnings,
    )?;
    if let Some(facts) = prepared
        .dotnet_facts()
        .filter(|_| framework == TestFramework::Dotnet)
    {
        super::dotnet_warnings::copied_inputs(&mut plan.warnings, root, facts, &changed_files);
        super::dotnet_warnings::extend_with_files(
            &mut plan.warnings,
            root,
            facts,
            args.warning_files(),
        );
        plan.warnings.extend(super::dotnet_warnings::evaluation(
            root,
            prepared.source_store(),
            facts,
            args.warning_files(),
        ));
    }
    if let Some(facts) = prepared
        .swift_facts()
        .filter(|_| framework == TestFramework::Swift)
    {
        super::swift_warnings::extend(&mut plan.warnings, root, facts);
    }
    trace("tests_plan.assemble", || {
        let mut warning_keys: HashSet<WarningKey> = plan.warnings.iter().map(warning_key).collect();
        let dependency_warnings = lockfile_analysis
            .warnings
            .iter()
            .filter(|w| accepts(&w.file))
            .chain(
                javascript_dependencies
                    .then_some(prepared.package_manifest_analysis.warnings.iter())
                    .into_iter()
                    .flatten(),
            )
            .chain(
                (framework == TestFramework::Swift)
                    .then_some(prepared.swift_resolved_analysis.warnings.iter())
                    .into_iter()
                    .flatten(),
            )
            .chain(
                (framework == TestFramework::Swift)
                    .then_some(prepared.swift_manifest_analysis.warnings.iter())
                    .into_iter()
                    .flatten(),
            )
            .chain(
                (framework == TestFramework::Dotnet)
                    .then_some(prepared.dotnet_dependency_analysis.warnings.iter())
                    .into_iter()
                    .flatten(),
            );
        for warning in dependency_warnings {
            if warning_keys.insert(warning_key(warning)) {
                plan.warnings.push(warning.clone());
            }
        }
    });
    if let Some(input) = prepared.changes_input().filter(|input| input.has_work()) {
        changes::apply(prepared, input, Some(framework), tests, &mut plan);
    }
    Ok(plan)
}
