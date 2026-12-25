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
    let (unread_page_tests, unread_pages) = crate::tests::unread_markdown::unread_page_tests(
        root,
        &impact_graph.unread_markdown,
        |page| super::bfs_path_find(&impact_graph.graph, page, &impact_graph.test_filter, root),
    );
    for test in &unread_page_tests {
        crate::tests::plan::merge_selected_by_test_file(root, &mut selected_map, test);
    }
    // The plan lists no changed files, so a warning about a queried page would
    // make it look like one that nobody asked about.
    let queried = changed_files
        .iter()
        .chain(deleted_files)
        .map(|file| crate::tests::plan::relative_path(root, file))
        .collect::<HashSet<_>>();
    warnings.extend(unread_pages.into_iter().filter(|warning| {
        !queried.contains(&warning.file) && warnings_seen.insert(warning_key(warning))
    }));
    let mut fallback_reasons = Vec::new();
    for (framework, projects, discovered) in [
        (
            crate::tests::TestFramework::Vitest,
            &impact_graph.vitest_projects,
            &impact_graph.vitest_discovered,
        ),
        (
            crate::tests::TestFramework::Jest,
            &impact_graph.jest_projects,
            &impact_graph.jest_discovered,
        ),
    ] {
        for warning in crate::tests::configured_plan::vitest_setup_fallback::warnings_for_framework(
            framework,
            root,
            Some(projects),
        ) {
            if warnings_seen.insert(warning_key(&warning)) {
                warnings.push(warning);
            }
        }
        let used = selected_map
            .values()
            .map(|test| test.test_file.clone())
            .collect::<HashSet<_>>();
        if let Some(mut fallback) =
            crate::tests::configured_plan::vitest_setup_fallback::selection_for_framework(
                framework,
                root,
                (changed_files, deleted_files),
                Some(projects),
                discovered,
                &used,
                usize::MAX,
            )
        {
            warnings.extend(
                fallback
                    .diagnostics
                    .drain(..)
                    .filter(|warning| warnings_seen.insert(warning_key(warning))),
            );
            for test in &fallback.picked {
                crate::tests::plan::merge_selected_by_test_file(root, &mut selected_map, test);
            }
            fallback_reasons.push(fallback.reason);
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
        fallback_triggered: !fallback_reasons.is_empty(),
        fallback_reason: (!fallback_reasons.is_empty()).then(|| fallback_reasons.join("; ")),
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
    crate::tests::unresolved_config::jest::append(
        root,
        &impact_graph.jest_gaps,
        &impact_graph.jest_projects,
        &mut plan,
    );
    plan
}
