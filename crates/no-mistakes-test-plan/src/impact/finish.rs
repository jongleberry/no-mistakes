use super::{
    warning_key, HashMap, HashSet, Path, PathBuf, SelectedTest, TestPlan, Warning, WarningKey,
};

mod inputs;
pub(super) use inputs::Inputs;

pub(super) fn finish(
    (root, config): (&Path, &super::NoMistakesConfig),
    impact_graph: &crate::impact_graph::ImpactGraph,
    inputs: &Inputs,
    mut selected_map: HashMap<PathBuf, SelectedTest>,
    mut warnings: Vec<Warning>,
    mut warnings_seen: HashSet<WarningKey>,
) -> TestPlan {
    let Inputs {
        changed_files,
        deleted_files,
        whole_files,
        uncertain_files,
        start_nodes,
    } = inputs;
    let (unread_page_tests, unread_pages) =
        crate::unread_markdown::unread_page_tests(root, &impact_graph.unread_markdown, |page| {
            super::bfs_path_find(&impact_graph.graph, page, &impact_graph.test_filter, root)
        });
    for test in &unread_page_tests {
        crate::plan::merge_selected_by_test_file(root, &mut selected_map, test);
    }
    // The plan lists no changed files, so a warning about a queried page would
    // make it look like one that nobody asked about.
    let queried = changed_files
        .iter()
        .chain(deleted_files)
        .map(|file| no_mistakes_core::tests::plan::relative_path(root, file))
        .collect::<HashSet<_>>();
    warnings.extend(unread_pages.into_iter().filter(|warning| {
        !queried.contains(&warning.file) && warnings_seen.insert(warning_key(warning))
    }));
    let mut fallback_reasons = Vec::new();
    fallback_reasons.extend(crate::configured_plan::CargoPlanView::add_impact(
        root,
        config,
        impact_graph,
        (whole_files, uncertain_files),
        &mut selected_map,
        (&mut warnings, &mut warnings_seen),
    ));
    for (framework, projects, discovered) in [
        (
            no_mistakes_core::tests::TestFramework::Vitest,
            &impact_graph.vitest_projects,
            &impact_graph.vitest_discovered,
        ),
        (
            no_mistakes_core::tests::TestFramework::Jest,
            &impact_graph.jest_projects,
            &impact_graph.jest_discovered,
        ),
    ] {
        for warning in crate::configured_plan::vitest_setup_fallback::warnings_for_framework(
            framework,
            root,
            Some(projects),
        ) {
            if warnings_seen.insert(warning_key(&warning)) {
                warnings.push(warning);
            }
        }
        if framework == no_mistakes_core::tests::TestFramework::Vitest {
            crate::configured_plan::vitest_alias_fallback::apply_union(
                root,
                (changed_files, deleted_files),
                projects,
                (discovered, Some(&impact_graph.test_filter)),
                &mut selected_map,
                (&mut warnings, &mut warnings_seen),
                &mut fallback_reasons,
            );
        }
        let used = selected_map
            .values()
            .map(|test| test.test_file.clone())
            .collect::<HashSet<_>>();
        if let Some(mut fallback) =
            crate::configured_plan::vitest_setup_fallback::selection_for_framework(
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
                    .filter(|w| warnings_seen.insert(warning_key(w))),
            );
            for test in &fallback.picked {
                crate::plan::merge_selected_by_test_file(root, &mut selected_map, test);
            }
            fallback_reasons.push(fallback.reason);
        }
    }

    crate::plan::warnings::resource_warnings::finish_generic(
        (
            root,
            &impact_graph.graph,
            start_nodes,
            &impact_graph.test_filter,
        ),
        &selected_map,
        &mut warnings,
        &mut warnings_seen,
        no_mistakes_core::tests::WarningFiles::All,
    );
    let mut selected_tests: Vec<SelectedTest> = selected_map.into_values().collect();
    for test in &mut selected_tests {
        // A package fallback adds its directory as a synthetic trigger. Keep
        // the actual path from a queried file first when both are available.
        test.reasons.sort_by(|a, b| {
            queried
                .contains(&b.changed_file)
                .cmp(&queried.contains(&a.changed_file))
                .then_with(|| a.changed_file.cmp(&b.changed_file))
        });
    }
    selected_tests.sort_by(|a, b| a.test_file.cmp(&b.test_file));

    let mut plan = TestPlan {
        changed_files: Vec::new(),
        selected_tests,
        groups: Vec::new(),
        warnings,
        fallback_triggered: !fallback_reasons.is_empty(),
        fallback_reason: (!fallback_reasons.is_empty()).then(|| fallback_reasons.join("; ")),
        ..Default::default()
    };
    crate::unresolved_config::apply_project_warnings(
        root,
        impact_graph.graph.unresolved_playwright_projects(),
        changed_files.iter(),
        deleted_files,
        &[],
        &impact_graph.sources,
        &mut plan,
    );
    crate::unresolved_config::apply_vitest_project_warnings(
        root,
        &impact_graph.vitest_plan_gaps,
        changed_files.iter().chain(deleted_files),
        || Some(&impact_graph.graph),
        &mut plan,
    );
    crate::unresolved_config::jest::append(
        root,
        &impact_graph.jest_gaps,
        &impact_graph.jest_projects,
        impact_graph.jest_conditional_targets,
        &impact_graph
            .graph
            .jest_docblock_invalid()
            .map(|(path, line)| (path.clone(), line))
            .collect(),
        &mut plan,
    );
    plan
}
