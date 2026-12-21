impl DepGraph {
    fn emit_mapped_imports(
        &self,
        tests: &[PathBuf],
        project: &VitestSetupProject,
        mapper: &[crate::integration_tests::test_config::jest::mapper::CompiledModuleNameMapping],
        known_files: &crate::fx::PathSet,
        edges: &mut Vec<CanonicalEdge<NodeId, EdgeKind>>,
    ) -> SuppressedImportEdges {
        let mut pending = tests.to_vec();
        let mut parents: FxHashMap<PathBuf, Vec<PathBuf>> = fx_map();
        for (setup, _) in &project.setups {
            parents
                .entry(setup.clone())
                .or_default()
                .extend_from_slice(tests);
            pending.push(setup.clone());
        }
        let mut seen = crate::fx::PathSet::default();
        let mut mappings = Vec::new();
        let mut replaced = crate::fx::FxHashSet::default();
        while let Some(source) = pending.pop() {
            if !seen.insert(source.clone()) {
                continue;
            }
            let Some(targets) = self.import_targets.get(&source) else {
                continue;
            };
            let mut kept_ordinary = crate::fx::PathSet::default();
            let mut candidate_replaced = crate::fx::PathSet::default();
            let mut follow = |path: &PathBuf| {
                parents
                    .entry(path.clone())
                    .or_default()
                    .push(source.clone());
                pending.push(path.clone());
            };
            for (specifier, records) in &targets.records {
                let ordinary = records
                    .by_kind
                    .values()
                    .filter(|r| r.dependency_eligible)
                    .filter_map(|r| match &r.target {
                        ImportTarget::File(path) => Some(path),
                        _ => None,
                    });
                if let Some(resolved) = resolve_mapped_target(mapper, specifier, known_files) {
                    follow(&resolved);
                    mappings.push((source.clone(), resolved.clone()));
                    kept_ordinary.insert(resolved.clone());
                    for path in ordinary {
                        if path != &resolved {
                            candidate_replaced.insert(path.clone());
                        }
                    }
                } else {
                    for path in ordinary {
                        follow(path);
                        kept_ordinary.insert(path.clone());
                    }
                }
            }
            for ordinary in candidate_replaced {
                if !kept_ordinary.contains(&ordinary) {
                    replaced.insert((source.clone(), ordinary));
                }
            }
        }
        let mut reachable: FxHashMap<PathBuf, crate::fx::PathSet> = fx_map();
        while let Some((source, target)) = mappings.pop() {
            if reachable
                .entry(source.clone())
                .or_default()
                .insert(target.clone())
            {
                mappings.extend(
                    parents
                        .get(&source)
                        .into_iter()
                        .flatten()
                        .map(|parent| (parent.clone(), target.clone())),
                );
            }
        }
        for test in tests {
            for target in reachable.remove(test).into_iter().flatten() {
                edges.push(CanonicalEdge::new(
                    NodeId::file(test),
                    NodeId::file(target),
                    EdgeKind::Import,
                ));
            }
        }
        replaced
    }

    fn collect_suppressed_mapped_edges(
        &self,
        owners: &[Vec<PathBuf>],
        project_replaced: &[SuppressedImportEdges],
        edges: &mut Vec<CanonicalEdge<NodeId, EdgeKind>>,
    ) -> SuppressedImportEdges {
        let owner_sets: Vec<crate::fx::PathSet> =
            owners.iter().map(|t| t.iter().cloned().collect()).collect();
        let setup_sets: Vec<crate::fx::PathSet> = self
            .vitest_setup_projects
            .iter()
            .map(|p| p.setups.iter().map(|(s, _)| s.clone()).collect())
            .collect();
        let mut candidates = crate::fx::FxHashSet::default();
        for set in project_replaced {
            candidates.extend(set.iter().cloned());
        }
        let mut suppressed = crate::fx::FxHashSet::default();
        for pair in candidates {
            let (source, ordinary_target) = &pair;
            let rev_files = self.reverse_file_importers(source);
            let test_projects: Vec<usize> = owner_sets
                .iter()
                .enumerate()
                .filter_map(|(idx, set)| set.contains(source).then_some(idx))
                .collect();
            let setup_projects: Vec<usize> = setup_sets
                .iter()
                .enumerate()
                .filter_map(|(idx, set)| {
                    (!owners[idx].is_empty() && set.contains(source)).then_some(idx)
                })
                .collect();
            if rev_files.is_empty() {
                if test_projects
                    .iter()
                    .any(|&idx| !project_replaced[idx].contains(&pair))
                {
                    continue;
                }
                for &idx in &setup_projects {
                    if !project_replaced[idx].contains(&pair) {
                        for test in &owners[idx] {
                            edges.push(CanonicalEdge::new(
                                NodeId::file(test),
                                NodeId::file(ordinary_target),
                                EdgeKind::Import,
                            ));
                        }
                    }
                }
                suppressed.insert(pair);
            } else if !setup_projects
                .iter()
                .any(|&idx| !project_replaced[idx].contains(&pair))
                && rev_files.iter().all(|importer| {
                    self.reverse_file_importers(importer).is_empty()
                        && owner_sets.iter().any(|set| set.contains(*importer))
                        && owner_sets
                            .iter()
                            .enumerate()
                            .filter(|(_, set)| set.contains(*importer))
                            .all(|(idx, _)| project_replaced[idx].contains(&pair))
                })
            {
                suppressed.insert(pair);
            }
        }
        suppressed
    }

    fn reverse_file_importers(&self, source: &Path) -> Vec<&Path> {
        let Some(adj) = self.edges.reverse().get(&NodeId::file(source)) else {
            return Vec::new();
        };
        adj.neighbors
            .iter()
            .filter_map(|(node, _)| node.as_file().filter(|path| *path != source))
            .collect()
    }
}
