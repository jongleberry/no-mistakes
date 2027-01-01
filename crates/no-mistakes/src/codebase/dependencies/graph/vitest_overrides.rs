// Resolve once per distinct condition set, before walking any project's
// importers. Keep only the lookups whose targets differ from the graph.
type VitestOverrides<'a> = FxHashMap<(&'a Path, &'a str), Vec<PathBuf>>;

// Keep distinct mappings to the same file separate until each reaches a test.
type MappedTarget = (PathBuf, EdgeKind, Option<usize>);

impl DepGraph {
    fn vitest_overrides<'a>(
        &'a self,
        known: &crate::fx::PathSet,
    ) -> Vec<Option<std::sync::Arc<VitestOverrides<'a>>>> {
        use crate::integration_tests::test_config::jest::mapper::BoundMapper;
        let mut profiles = fx_map();
        self.vitest_setup_projects
            .iter()
            .map(|project| {
                let resolver =
                    project
                        .module_name_mapper
                        .iter()
                        .find_map(|mapper| match mapper {
                            BoundMapper::Vitest(resolver) => Some(resolver),
                            _ => None,
                        })?;
                let entry = profiles.entry(resolver.condition_key()).or_insert_with(|| {
                    let mut overrides = fx_map();
                    for (source, targets) in &self.import_targets {
                        for (specifier, records) in &targets.records {
                            let mut paths = Vec::new();
                            for (kind, record) in records.iter_by_kind() {
                                let require = matches!(targets.emitted_load(kind), ImportKind::Require | ImportKind::RequireResolve);
                                for path in resolver.targets(source, specifier, require, |p| known.contains(p)) {
                                    // Preserve barrel selection when this load already
                                    // reaches the file via the compiler or runtime.
                                    if matches!(&record.target, ImportTarget::File(target) if target.as_ref() == path.as_path())
                                        || record.workspace_entry.as_ref().is_some_and(|entry| entry.as_ref() == path.as_path())
                                        || paths.contains(&path)
                                    {
                                        continue;
                                    }
                                    paths.push(path);
                                }
                            }
                            if !paths.is_empty() {
                                overrides.insert((source.as_ref(), specifier.as_ref()), paths);
                            }
                        }
                    }
                    std::sync::Arc::new(overrides)
                });
                Some(std::sync::Arc::clone(entry))
            })
            .collect()
    }

    fn emit_reachable_mappings(
        &self,
        tests: &[PathBuf],
        parents: &FxHashMap<PathBuf, Vec<PathBuf>>,
        mut mappings: Vec<(PathBuf, PathBuf, EdgeKind, Option<usize>)>,
        edges: &mut Vec<CanonicalEdge<NodeId, EdgeKind>>,
    ) -> EmittedAliases {
        let mut reachable: FxHashMap<PathBuf, FxHashSet<MappedTarget>> = fx_map();
        while let Some((source, target, kind, mapping)) = mappings.pop() {
            if reachable
                .entry(source.clone())
                .or_default()
                .insert((target.clone(), kind, mapping))
            {
                mappings.extend(
                    parents
                        .get(&source)
                        .into_iter()
                        .flatten()
                        .map(|parent| (parent.clone(), target.clone(), kind, mapping)),
                );
            }
        }
        let mut emitted_aliases = FxHashSet::default();
        for test in tests {
            for (target, kind, mapping) in reachable.remove(test).into_iter().flatten() {
                if self.include_mapped_imports || kind == EdgeKind::Resource {
                    if let Some(index) = mapping {
                        emitted_aliases.insert((index, crate::codebase::ts_resolver::normalize_path(&target)));
                    }
                    edges.push(CanonicalEdge::new(NodeId::file(test), NodeId::file(target), kind));
                }
            }
        }
        emitted_aliases
    }
}
