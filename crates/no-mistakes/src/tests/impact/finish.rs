use super::{
    warning_key, HashMap, HashSet, Path, PathBuf, SelectedTest, TestPlan, Warning, WarningKey,
};

pub(super) fn finish(
    root: &Path,
    impact_graph: &crate::tests::impact_graph::ImpactGraph,
    changed_files: &[PathBuf],
    deleted_files: &[PathBuf],
    mut selected_map: HashMap<PathBuf, SelectedTest>,
    mut warnings: Vec<Warning>,
    mut warnings_seen: HashSet<WarningKey>,
) -> TestPlan {
    for warning in crate::tests::configured_plan::vitest_setup_fallback::warnings(
        root,
        Some(&impact_graph.vitest_projects),
    ) {
        if warnings_seen.insert(warning_key(&warning)) {
            warnings.push(warning);
        }
    }
    let used = selected_map
        .values()
        .map(|test| test.test_file.clone())
        .collect::<HashSet<_>>();
    let mut vitest_fallback = crate::tests::configured_plan::vitest_setup_fallback::selection(
        root,
        changed_files,
        deleted_files,
        Some(&impact_graph.vitest_projects),
        &impact_graph.vitest_discovered,
        &used,
        usize::MAX,
    );
    if let Some(fallback) = &mut vitest_fallback {
        warnings.extend(
            fallback
                .diagnostics
                .drain(..)
                .filter(|warning| warnings_seen.insert(warning_key(warning))),
        );
        for test in &fallback.picked {
            crate::tests::plan::merge_selected_by_test_file(root, &mut selected_map, test);
        }
    }

    let mut selected_tests: Vec<SelectedTest> = selected_map.into_values().collect();
    for test in &mut selected_tests {
        test.reasons
            .sort_by(|a, b| a.changed_file.cmp(&b.changed_file));
    }
    selected_tests.sort_by(|a, b| a.test_file.cmp(&b.test_file));
    warnings.sort_by(|a, b| {
        (&a.file, a.line, &a.r#type, &a.message).cmp(&(&b.file, b.line, &b.r#type, &b.message))
    });

    let mut plan = TestPlan {
        changed_files: Vec::new(),
        selected_tests,
        groups: Vec::new(),
        warnings,
        fallback_triggered: vitest_fallback.is_some(),
        fallback_reason: vitest_fallback.map(|fallback| fallback.reason),
        ..Default::default()
    };
    crate::tests::unresolved_config::apply_project_warnings(
        root,
        impact_graph.graph.unresolved_playwright_projects(),
        &mut plan,
    );
    crate::tests::unresolved_config::apply_vitest_project_warnings(
        root,
        &impact_graph.unresolved_vitest_projects,
        &mut plan,
    );
    plan
}
