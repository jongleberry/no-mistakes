#[derive(Default)]
struct ProjectMapperWalk {
    seen: crate::fx::PathSet,
    parents: FxHashMap<PathBuf, Vec<PathBuf>>,
    replaced: SuppressedImportEdges,
}

impl DepGraph {
    fn emit_mapped_imports(
        &self,
        tests: &[PathBuf],
        project: &VitestSetupProject,
        mapper: &[crate::integration_tests::test_config::jest::mapper::CompiledModuleNameMapping],
        known_files: &crate::fx::PathSet,
        edges: &mut Vec<CanonicalEdge<NodeId, EdgeKind>>,
    ) -> ProjectMapperWalk {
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
                if !mapper.is_empty() {
                    if let Some(resolved) = resolve_mapped_target(mapper, specifier, known_files) {
                        follow(&resolved);
                        mappings.push((source.clone(), resolved.clone()));
                        kept_ordinary.insert(resolved.clone());
                        for path in ordinary {
                            if path != &resolved {
                                candidate_replaced.insert(path.clone());
                            }
                        }
                        continue;
                    }
                }
                for path in ordinary {
                    follow(path);
                    kept_ordinary.insert(path.clone());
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
        ProjectMapperWalk {
            seen,
            parents,
            replaced,
        }
    }
}
