use super::{
    global_config, global_config_fallback, global_config_trigger, relative_path, Confidence,
    ImpactReason, Path, PathBuf, PlanArgs, SelectedTest, TestPlan, Warning,
};

pub(super) fn global_fallback_plan(
    args: &PlanArgs,
    prepared: &no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest,
    changed_files: &[PathBuf],
) -> Option<TestPlan> {
    let root = &prepared.root;
    let lockfile_analysis = &prepared.lockfile_analysis;
    // 2b. Determine fallback trigger.
    //
    // Every full-suite fallback is explicit opt-in, including diff-only and
    // binary lockfiles whose contents cannot be analyzed.
    let fallback_reason = global_config_fallback(args)
        .then(|| {
            warning_trigger(
                root,
                lockfile_analysis.fallback_triggered,
                &lockfile_analysis.warnings,
            )
            .or_else(|| {
                prepared
                    .package_manifest_analysis
                    .fallback_trigger()
                    .cloned()
            })
            .or_else(|| {
                [
                    (
                        prepared.swift_resolved_analysis.fallback_triggered,
                        &prepared.swift_resolved_analysis.warnings,
                    ),
                    (
                        prepared.swift_manifest_analysis.fallback_triggered,
                        &prepared.swift_manifest_analysis.warnings,
                    ),
                    (
                        prepared.dotnet_dependency_analysis.fallback_triggered,
                        &prepared.dotnet_dependency_analysis.warnings,
                    ),
                ]
                .into_iter()
                .find_map(|(triggered, warnings)| warning_trigger(root, triggered, warnings))
            })
            .or_else(|| global_config_trigger(root, changed_files, None, prepared))
        })
        .flatten();

    if let Some((reason, trigger_file)) = fallback_reason {
        let relative_changed = relative_path(root, &trigger_file);
        let all_test_files = global_config::discover_all_tests_from_prepared(prepared);
        let mut selected_tests = Vec::new();
        for test in all_test_files {
            let rel_test = relative_path(root, &test);
            selected_tests.push(SelectedTest {
                kind: None,
                native_scope: Default::default(),
                test_file: rel_test.clone(),
                confidence: Confidence::High,
                targets: Vec::new(),
                reasons: vec![ImpactReason::new(
                    relative_changed.clone(),
                    vec![relative_changed.clone(), rel_test],
                    vec!["global configuration".to_string()],
                    Vec::new(),
                )],
            });
        }
        selected_tests.sort_by(|a, b| a.test_file.cmp(&b.test_file));
        return Some(TestPlan {
            changed_files: Vec::new(),
            selected_tests,
            groups: Vec::new(),
            warnings: {
                let mut warnings = lockfile_analysis.warnings.clone();
                warnings.extend(prepared.package_manifest_analysis.warnings.iter().cloned());
                warnings.extend(prepared.swift_resolved_analysis.warnings.iter().cloned());
                warnings.extend(prepared.swift_manifest_analysis.warnings.iter().cloned());
                warnings.extend(prepared.dotnet_dependency_analysis.warnings.iter().cloned());
                warnings.extend(prepared.tsconfig_warnings(None));
                warnings
            },
            fallback_triggered: true,
            fallback_reason: Some(reason),
            ..Default::default()
        });
    }

    None
}

fn warning_trigger(
    root: &Path,
    triggered: bool,
    warnings: &[Warning],
) -> Option<(String, PathBuf)> {
    triggered
        .then(|| {
            warnings
                .iter()
                .find(|warning| {
                    no_mistakes_core::tests::lockfile_changes::native_framework(&warning.file)
                        .is_none()
                })
                .map(|warning| {
                    (
                        warning.message.clone(),
                        no_mistakes_core::config::resolve(root, Path::new(&warning.file)),
                    )
                })
        })
        .flatten()
}
