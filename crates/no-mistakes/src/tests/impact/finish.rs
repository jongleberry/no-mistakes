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

    let changed: Vec<&Path> = changed_files
        .iter()
        .chain(deleted_files)
        .map(PathBuf::as_path)
        .collect();
    warnings.extend(dart_warnings(root, impact_graph, &changed, &selected_map));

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

/// The report holds only proven tests, so it names the Dart files that can hide
/// another one.
fn dart_warnings(
    root: &Path,
    impact_graph: &crate::tests::impact_graph::ImpactGraph,
    changed: &[&Path],
    selected: &HashMap<PathBuf, SelectedTest>,
) -> Vec<Warning> {
    let files = impact_graph
        .graph
        .all_files()
        .filter_map(|node| node.as_file());
    let open: Vec<PathBuf> = files
        .filter(|path| path.extension().is_some_and(|ext| ext == "dart"))
        .filter(|path| {
            impact_graph.test_filter.is_match(root, path) && !selected.contains_key(*path)
        })
        .map(Path::to_path_buf)
        .collect();
    let gaps = impact_graph.graph.dart_gaps_reaching(changed, &open);
    let outcome = "This report leaves them out, and `tests plan dart` selects them";
    gaps.iter()
        .map(|gap| {
            let file = crate::tests::plan::relative_path(root, &gap.file);
            crate::tests::configured_plan::dart_gaps::warning(gap, file, outcome)
        })
        .collect()
}
