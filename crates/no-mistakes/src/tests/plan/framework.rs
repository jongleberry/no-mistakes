use super::{
    changes, global_config, warning_key, HashSet, Path, PlanArgs, Result, TestPlan, Warning,
    WarningKey,
};
use crate::codebase::ts_source::relative_slash_path;
pub(super) fn generate_framework_plan(
    args: &PlanArgs,
    prepared: &crate::tests::prepared_plan::PreparedTestPlanRequest,
    framework: crate::tests::TestFramework,
    timing: Option<&mut crate::impacted_checks::timing::TimingTracker>,
) -> Result<TestPlan> {
    let (root, config, collected) = (&prepared.root, &prepared.config, &prepared.collected);
    let changed_files = prepared.planning_changed_files(Some(framework));
    let deleted_files = &collected.deleted;
    let lockfile_analysis = &prepared.lockfile_analysis;
    if args.direct_test_owner {
        return crate::tests::configured_plan::generate_direct_test_owner_plan_with_prepared(
            framework, prepared,
        );
    }
    // Compute lockfile changed packages for BFS tracing in framework plans — same
    // structure as the non-framework §4b path below. Parseable lockfile diffs no
    // longer force an unconditional full-suite fallback; we wire the packages into
    // the configured-plan dependencies group instead.
    // fallback_triggered means binary / invalid-ref / diff-only — no parseable diff available.
    // Full-suite selection still requires the effective global fallback opt-in.
    let javascript_dependencies =
        crate::tests::prepared_plan::javascript_dependency_framework(Some(framework));
    let forced_fallback = crate::perf_trace::trace("tests_plan.fallback", || {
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
                if javascript_dependencies && lockfile_analysis.fallback_triggered {
                    lockfile_analysis.warnings.first().map(|w| {
                        (
                            w.message.clone(),
                            crate::config::resolve(root, Path::new(&w.file)),
                        )
                    })
                } else {
                    None
                }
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
                if framework == crate::tests::TestFramework::Swift
                    && prepared.swift_resolved_analysis.fallback_triggered
                {
                    prepared
                        .swift_resolved_analysis
                        .warnings
                        .first()
                        .map(|warning| {
                            (
                                warning.message.clone(),
                                crate::config::resolve(root, Path::new(&warning.file)),
                            )
                        })
                } else {
                    None
                }
            })
            .or_else(|| {
                (framework == crate::tests::TestFramework::Swift
                    && prepared.swift_manifest_analysis.fallback_triggered)
                    .then(|| {
                        let warning = prepared
                            .swift_manifest_analysis
                            .warnings
                            .first()
                            .expect("fallback warning");
                        (
                            warning.message.clone(),
                            crate::config::resolve(root, Path::new(&warning.file)),
                        )
                    })
            })
            .or_else(|| {
                (framework == crate::tests::TestFramework::Dotnet
                    && prepared.dotnet_dependency_analysis.fallback_triggered)
                    .then(|| {
                        let warning = prepared
                            .dotnet_dependency_analysis
                            .warnings
                            .first()
                            .expect(".NET dependency fallback warning");
                        (
                            warning.message.clone(),
                            crate::config::resolve(root, Path::new(&warning.file)),
                        )
                    })
            })
    });
    let discovered_tests = crate::perf_trace::trace("tests_plan.discovery", || {
        crate::tests::configured_plan::discover_framework_tests_from_prepared(
            args, framework, prepared,
        )
    })?;
    let mut plan = crate::tests::configured_plan::generate_configured_plan_with_prepared(
        crate::tests::configured_plan::ConfiguredPlanInputs {
            args,
            framework,
            root,
            config,
            changed_files: &changed_files,
            deleted_files,
            diff_files: &collected.diff_files,
            lockfile_changed_packages: if javascript_dependencies {
                &prepared.lockfile_changed_packages
            } else {
                &[]
            },
            workspace_map: &prepared.workspace_map,
            forced_fallback,
            discovered_tests: &discovered_tests,
            prepared,
            timing,
        },
    )?;
    if let Some(facts) = prepared
        .dotnet_facts()
        .filter(|_| framework == crate::tests::TestFramework::Dotnet)
    {
        plan.warnings
            .extend(facts.projects.values().filter_map(|project| {
                let error = project.xml_error.as_ref()?;
                Some(Warning {
                    r#type: "dotnet-incomplete-project".into(),
                    file: relative_slash_path(root, &project.project_path),
                    line: None,
                    message: format!(
                        "Incomplete project analysis. Fix the malformed MSBuild XML: {error}"
                    ),
                })
            }));
    }
    crate::perf_trace::trace("tests_plan.assemble", || {
        let mut warning_keys: HashSet<WarningKey> = plan.warnings.iter().map(warning_key).collect();
        let dependency_warnings = javascript_dependencies
            .then_some(lockfile_analysis.warnings.iter())
            .into_iter()
            .flatten()
            .chain(
                javascript_dependencies
                    .then_some(prepared.package_manifest_analysis.warnings.iter())
                    .into_iter()
                    .flatten(),
            )
            .chain(
                (framework == crate::tests::TestFramework::Swift)
                    .then_some(prepared.swift_resolved_analysis.warnings.iter())
                    .into_iter()
                    .flatten(),
            )
            .chain(
                (framework == crate::tests::TestFramework::Swift)
                    .then_some(prepared.swift_manifest_analysis.warnings.iter())
                    .into_iter()
                    .flatten(),
            )
            .chain(
                (framework == crate::tests::TestFramework::Dotnet)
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
        changes::apply(
            prepared,
            input,
            Some(framework),
            discovered_tests,
            &mut plan,
        );
    }
    Ok(plan)
}
