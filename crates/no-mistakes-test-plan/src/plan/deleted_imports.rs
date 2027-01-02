use super::{
    relative_path, trace_deleted_importer, HashMap, HashSet, PathBuf, Result, SelectedTest,
};
use crate::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::codebase::test_discovery::DiscoveredTests;
use no_mistakes_core::tests::TestFramework;

pub(crate) enum HookScope<'a> {
    Generic,
    Recover(&'a mut HashMap<PathBuf, SelectedTest>, HashSet<PathBuf>),
    Playwright(
        &'a DiscoveredTests,
        &'a mut Vec<SelectedTest>,
        &'a mut HashMap<PathBuf, SelectedTest>,
        HashSet<PathBuf>,
    ),
    Other,
}

/// Missing targets have no live edge. Start at their eligible importers and
/// retain the deleted file as the first step of each selection reason.
pub(crate) fn deleted_import_tests(
    prepared: &PreparedTestPlanRequest,
    catalog: Option<(TestFramework, &HashSet<PathBuf>)>,
    mut hooks: HookScope<'_>,
) -> Result<Vec<SelectedTest>> {
    let deleted = import_deletions(prepared);
    if deleted.is_empty() {
        return Ok(Vec::new());
    }
    let mut selected = HashMap::new();
    let graph = prepared.graph()?;
    if let HookScope::Playwright(_, _, _, prerequisites) | HookScope::Recover(_, prerequisites) =
        &mut hooks
    {
        prerequisites.extend(
            graph
                .playwright_setup_projects()
                .flat_map(|(owner, _)| owner.tests.iter().cloned()),
        );
    }
    for (path, importers) in prepared.deleted_import_dependents(deleted.iter().cloned())? {
        let relative = relative_path(&prepared.root, &path);
        for importer in importers {
            trace_deleted_importer(
                &importer,
                &relative,
                graph,
                prepared.test_filter(),
                &prepared.root,
                &mut selected,
                &mut hooks,
            );
        }
    }
    // Unconfigured plans already walk every deleted node. Runner plans need
    // phantom resource and generator edges too, even when setup recovery is disabled.
    if let Some((framework, _)) = catalog {
        let include_setup_edges = framework == TestFramework::Bun;
        use no_mistakes_core::codebase::dependencies::graph::{EdgeKind, NodeId};
        for path in &deleted {
            let relative = relative_path(&prepared.root, path);
            if let Some(neighbors) = graph.dependents_of_node(&NodeId::file(path)) {
                for (neighbor, kind) in neighbors {
                    if let (
                        NodeId::File(neighbor_path),
                        EdgeKind::Resource | EdgeKind::GeneratedSource | EdgeKind::AssetImport,
                        _,
                    )
                    | (NodeId::File(neighbor_path), EdgeKind::VitestSetup(_), true) =
                        (neighbor, kind, include_setup_edges)
                    {
                        trace_deleted_importer(
                            neighbor_path,
                            &relative,
                            graph,
                            prepared.test_filter(),
                            &prepared.root,
                            &mut selected,
                            &mut hooks,
                        );
                    }
                }
            }
        }
    }
    for path in &deleted {
        super::angular::deleted_replacement_tests(
            graph,
            &prepared.root,
            path,
            |file| prepared.test_filter().is_match(&prepared.root, file),
            &mut selected,
        );
    }
    if let HookScope::Recover(possible, _) | HookScope::Playwright(_, _, possible, _) = hooks {
        for test in possible.values_mut() {
            test.dedup_reasons_from(0);
        }
    }
    let mut tests: Vec<_> = selected
        .into_iter()
        .filter(|(path, _)| catalog.is_none_or(|(_, files)| files.contains(path)))
        .map(|(_, test)| test.unique_reasons())
        .collect();
    tests.sort_by(|a, b| a.test_file.cmp(&b.test_file));
    Ok(tests)
}

/// Explicit paths have no diff status. The prepared request already separated
/// live files and warned about missing paths unknown to Git. Reuse both facts
/// without assigning Git diff provenance to the caller's input.
pub fn import_deletions(prepared: &PreparedTestPlanRequest) -> Vec<PathBuf> {
    let collected = &prepared.collected;
    let mut deleted = collected.deleted.clone();
    if collected.manual_files.is_empty() {
        return deleted;
    }
    let live: HashSet<_> = prepared.changed_files.iter().collect();
    let unknown: HashSet<_> = collected
        .unknown_files
        .iter()
        .map(|w| w.file.as_str())
        .collect();
    for path in &collected.manual_files {
        if !live.contains(path) && !unknown.contains(relative_path(&prepared.root, path).as_str()) {
            deleted.push(path.clone());
        }
    }
    deleted
}

/// Generic plans have a file catalog but no runner targets. Recover deleted
/// prerequisites against retained project matchers, then apply the same live
/// file scope as the rest of the generic plan.
pub fn generic(prepared: &PreparedTestPlanRequest, live: &[PathBuf]) -> Result<Vec<SelectedTest>> {
    let mut possible = HashMap::new();
    let hooks = HookScope::Recover(&mut possible, HashSet::new());
    let mut selected = deleted_import_tests(prepared, None, hooks)?;
    let deleted = import_deletions(prepared);
    if deleted.is_empty() {
        return Ok(selected);
    }
    let graph = prepared.graph()?;
    if graph.playwright_setup_projects().next().is_none() {
        return Ok(selected);
    }
    let files = live.iter().cloned().collect::<HashSet<_>>();
    let mut discovered = DiscoveredTests::default();
    discovered.tests.extend_from_slice(live);
    let (candidates, _) = crate::configured_plan::project_dependents(
        &prepared.root,
        graph,
        &discovered,
        deleted.iter().map(|path| (path, true)),
        &files,
        selected.iter().chain(possible.values()),
    );
    for mut test in candidates {
        let path =
            no_mistakes_invocation::RepoPath::resolve_os_path(&prepared.root, &test.test_file);
        if files.contains(&path) {
            test.targets.clear();
            selected.push(test);
        }
    }
    Ok(selected)
}

pub fn configured_deleted_imports(
    prepared: &PreparedTestPlanRequest,
    framework: no_mistakes_core::tests::TestFramework,
    catalog: &HashSet<PathBuf>,
    discovered: &DiscoveredTests,
    targeted: &mut Vec<SelectedTest>,
) -> Result<(Vec<SelectedTest>, Vec<SelectedTest>)> {
    if !crate::prepared_plan::javascript_dependency_framework(Some(framework)) {
        return Ok((Vec::new(), Vec::new()));
    }
    // Possible owners of a hook can fall outside the discovered catalog.
    // Route them through the same target and budget handling as edits.
    let mut possible = HashMap::new();
    let hooks = if framework == TestFramework::Playwright {
        HookScope::Playwright(discovered, targeted, &mut possible, HashSet::new())
    } else {
        HookScope::Other
    };
    let deleted = deleted_import_tests(prepared, Some((framework, catalog)), hooks)?;
    Ok((deleted, possible.into_values().collect()))
}

pub fn deleted_group_candidates(
    deleted: &[SelectedTest],
    group: no_mistakes_core::config::v2::schema::TestPlanGroupType,
) -> Vec<SelectedTest> {
    use no_mistakes_core::config::v2::schema::TestPlanGroupType;
    // A direct reason contains only the deleted file and the importing test.
    deleted
        .iter()
        .filter(|test| match group {
            TestPlanGroupType::Direct => test.reasons.iter().any(|reason| reason.path.len() == 2),
            TestPlanGroupType::Dependencies => true,
            _ => false,
        })
        .cloned()
        .collect()
}
