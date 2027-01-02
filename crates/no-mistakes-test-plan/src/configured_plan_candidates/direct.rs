// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
fn direct_candidates(
    framework: no_mistakes_core::tests::args::TestFramework,
    context: CandidateContext<'_>,
    warnings: &mut Vec<Warning>,
    warnings_seen: &mut HashSet<WarningKey>,
) -> Vec<SelectedTest> {
    let CandidateContext {
        root,
        changed_files,
        graph,
        all_test_set,
        used,
        ..
    } = context;
    let mut self_selected: BTreeMap<String, SelectedTest> = BTreeMap::new();
    let mut hop_selected: BTreeMap<String, SelectedTest> = BTreeMap::new();
    for changed in changed_files {
        let count = self_selected.len() + hop_selected.len();
        if all_test_set.contains(changed) {
            let rel = relative_path(root, changed);
            if !used.contains(&rel) {
                self_selected.entry(rel.clone()).or_insert_with(|| {
                    let mut test = SelectedTest::without_reasons(rel.clone());
                    if count <= context.reason_limit {
                        test.reasons.push(ImpactReason::new(
                            rel.clone(),
                            vec![rel.clone()],
                            vec!["self".to_string()],
                            Vec::new(),
                        ));
                    }
                    test
                });
                if let Some(hop) = hop_selected.remove(&rel) {
                    merge_selected(self_selected.get_mut(&rel).expect("just inserted"), &hop);
                }
            }
        }
        let start = NodeId::file(changed);
        let Some(dependents) = graph.dependents_of_node(&start) else {
            continue;
        };
        let rel_changed = relative_path(root, changed);
        for (dependent, kind) in dependents {
            if !is_direct_owner_edge(*kind) {
                continue;
            }
            let NodeId::File(test_path) = dependent else {
                continue;
            };
            if !all_test_set.contains(test_path.as_ref()) {
                continue;
            }
            let rel_test = relative_path(root, test_path);
            if used.contains(&rel_test) {
                continue;
            }
            let alt_path = match context
                .vitest_mocks
                .map(|f| f.check_path(test_path.as_ref(), changed, &[(start.clone(), *kind)]))
            {
                Some(vitest_mocks::MockPathDecision::Drop) => continue,
                Some(vitest_mocks::MockPathDecision::KeepAlternate(path)) => Some(path),
                Some(vitest_mocks::MockPathDecision::KeepOriginal) | None => None,
            };
            let next = if let Some(path) = alt_path {
                let edge_path: Vec<_> = path.iter().map(|(_, k)| *k).collect();
                let reason = reason_from_path(
                    &rel_changed,
                    dependent,
                    &path,
                    &mut ReasonContext {
                        framework,
                        root,
                        graph,
                        warnings,
                        warnings_seen,
                    },
                );
                if self_selected.len() + hop_selected.len() > context.reason_limit {
                    if !self_selected.contains_key(&rel_test) {
                        hop_selected
                            .entry(rel_test.clone())
                            .or_insert_with(|| SelectedTest::without_reasons(rel_test));
                    }
                    continue;
                }
                SelectedTest {
                    kind: None,
                    native_scope: Default::default(),
                    test_file: rel_test.clone(),
                    confidence: path_confidence(&edge_path),
                    targets: Vec::new(),
                    reasons: vec![reason],
                }
            } else {
                push_resource_diagnostics_for_framework(
                    graph,
                    root,
                    test_path.as_ref(),
                    Some(framework),
                    warnings,
                    warnings_seen,
                );
                no_mistakes_core::tests::push_edge_warning(
                    graph,
                    root,
                    dependent,
                    &start,
                    *kind,
                    warnings,
                    warnings_seen,
                );
                if self_selected.len() + hop_selected.len() > context.reason_limit {
                    if !self_selected.contains_key(&rel_test) {
                        hop_selected
                            .entry(rel_test.clone())
                            .or_insert_with(|| SelectedTest::without_reasons(rel_test));
                    }
                    continue;
                }
                SelectedTest {
                    kind: None,
                    native_scope: Default::default(),
                    test_file: rel_test.clone(),
                    confidence: path_confidence(&[*kind]),
                    targets: Vec::new(),
                    reasons: vec![ImpactReason::new(
                        rel_changed.clone(),
                        vec![rel_changed.clone(), rel_test.clone()],
                        vec![impact_reason_label(*kind).to_string()],
                        vec![no_mistakes_core::tests::plan::resource_edge_detail(
                            graph, dependent, &start, *kind, root,
                        )],
                    )],
                }
            };
            if let Some(existing) = self_selected.get_mut(&rel_test) {
                merge_selected(existing, &next);
                continue;
            }
            hop_selected
                .entry(rel_test)
                .and_modify(|existing| merge_selected(existing, &next))
                .or_insert(next);
        }
    }
    // Self-selected changed tests keep the first-take budget ahead of
    // alphabetically earlier 1-hop importers.
    let mut selected: Vec<SelectedTest> = self_selected.into_values().collect();
    selected.extend(hop_selected.into_values());
    selected
}
/// One reverse hop that should win over multi-hop `dependencies` under a limit.
/// Import-family and same-directory `TestOf` edges are the direct owners;
/// markdown/resource/route hops and native module/namespace fan-out stay in
/// `dependencies`.
fn is_direct_owner_edge(kind: EdgeKind) -> bool {
    matches!(
        kind,
        EdgeKind::Import
            | EdgeKind::TypeImport
            | EdgeKind::DynamicImport
            | EdgeKind::Require
            | EdgeKind::RequireResolve
            | EdgeKind::WorkspaceImport
            | EdgeKind::WorkspaceTypeImport
            | EdgeKind::TestOf
    )
}
