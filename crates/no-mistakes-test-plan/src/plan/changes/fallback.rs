use super::{relative_path, DiscoveredTests, PreparedTestPlanRequest, TestFramework, TestPlan};

pub(super) fn unplanned_changed_file_reason(
    prepared: &PreparedTestPlanRequest,
    framework: Option<TestFramework>,
    discovered: &DiscoveredTests,
    plan: &TestPlan,
) -> Option<String> {
    let (early_reason, check_lockfile_seeds) =
        no_mistakes_core::perf_trace::trace("tests_plan.fallback", || {
            let config_fallback = match framework {
                Some(fw) => prepared.framework_config_trigger(fw).or_else(|| {
                    crate::plan::global_config::excluding_v2_config(
                        &prepared.root,
                        &prepared.collected.files,
                        Some(fw),
                        prepared,
                    )
                }),
                None => crate::plan::global_config::global_config_trigger(
                    &prepared.root,
                    &prepared.collected.files,
                    None,
                    prepared,
                ),
            };
            if let Some((reason, _)) = config_fallback {
                return (Some(reason), false);
            }
            if let Some(deleted) = prepared.collected.deleted.first() {
                return (
                    Some(format!(
                        "Deleted file in changes report: {}",
                        relative_path(&prepared.root, deleted)
                    )),
                    false,
                );
            }
            if let Some(reason) = dependency_fallback_reason(prepared, framework) {
                return (Some(reason), false);
            }
            if let Some(reason) = plan.warnings.iter().find_map(|warning| {
                let is_native =
                    no_mistakes_core::tests::lockfile_changes::native_framework(&warning.file)
                        .is_some();
                matches!(
                    warning.r#type.as_str(),
                    "fallback-warning"
                        | "deleted-file"
                        | no_mistakes_core::tests::plan_config::UNTRACED_DELETED_FILE_WARNING
                        | "swift-dependency-untraceable"
                        | "dotnet-dependency-untraceable"
                )
                .then_some(())
                .or_else(|| {
                    (warning.r#type == "package-dependency-untraceable" && !is_native).then_some(())
                })
                .map(|()| warning.message.clone())
            }) {
                return (Some(reason), false);
            }
            let check_lockfile_seeds = plan.fallback_triggered
                && plan.selected_tests.len() < discovered.tests.len()
                && !plan
                    .groups
                    .iter()
                    .any(|group| group.r#type == "dependencies")
                && prepared.lockfile_changed_packages.iter().any(|change| {
                    no_mistakes_core::tests::lockfile_changes::native_framework(
                        &change.lockfile_rel,
                    )
                    .is_none()
                        && no_mistakes_core::tests::lockfile_changes::applies(
                            &change.lockfile_rel,
                            framework,
                        )
                });
            (None, check_lockfile_seeds)
        });
    if early_reason.is_some() {
        return early_reason;
    }
    if check_lockfile_seeds {
        // Build the graph outside tests_plan.fallback/tests_plan.select so
        // tests_plan.facts and tests_plan.graph_build stay top-level serial spans.
        let _ = prepared.graph();
        return no_mistakes_core::perf_trace::trace("tests_plan.fallback", || {
            no_mistakes_core::tests::configured_plan::lockfile_seeds::first_untraceable_lockfile_dependency(
                prepared, discovered, framework,
            )
        });
    }
    None
}

fn dependency_fallback_reason(
    prepared: &PreparedTestPlanRequest,
    framework: Option<TestFramework>,
) -> Option<String> {
    let js = no_mistakes_core::tests::prepared_plan::javascript_dependency_framework(framework);
    let swift = matches!(framework, None | Some(TestFramework::Swift));
    let dotnet = matches!(framework, None | Some(TestFramework::Dotnet));
    if let Some(warning) = prepared.lockfile_analysis.warnings.iter().find(|w| {
        no_mistakes_core::tests::lockfile_changes::native_framework(&w.file).is_none()
            && no_mistakes_core::tests::lockfile_changes::applies(&w.file, framework)
    }) {
        return Some(warning.message.clone());
    }
    [
        (
            js && prepared
                .package_manifest_analysis
                .fallback_trigger()
                .is_some(),
            &prepared.package_manifest_analysis.warnings,
        ),
        (
            swift && prepared.swift_resolved_analysis.fallback_triggered,
            &prepared.swift_resolved_analysis.warnings,
        ),
        (
            swift && prepared.swift_manifest_analysis.fallback_triggered,
            &prepared.swift_manifest_analysis.warnings,
        ),
        (
            dotnet && prepared.dotnet_dependency_analysis.fallback_triggered,
            &prepared.dotnet_dependency_analysis.warnings,
        ),
    ]
    .into_iter()
    .find_map(|(triggered, warnings)| {
        triggered
            .then(|| warnings.first().map(|warning| warning.message.clone()))
            .flatten()
    })
}
