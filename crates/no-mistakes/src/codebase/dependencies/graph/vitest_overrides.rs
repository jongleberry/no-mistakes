// Resolve once per distinct condition set, before walking any project's
// importers. Keep only the lookups whose targets differ from the graph.
type VitestOverrides<'a> = FxHashMap<(&'a Path, &'a str), Vec<PathBuf>>;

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
                            let mut paths =
                                resolver.targets(source, specifier, |p| known.contains(p));
                            // Preserve symbol-level barrel selection for both the
                            // compiler target and the graph's parallel runtime entry.
                            paths.retain(|path| !records.by_kind.values().any(|record| {
                                matches!(&record.target, ImportTarget::File(target) if target == path)
                                    || record.workspace_entry.as_ref().is_some_and(|entry| entry.as_ref() == path.as_path())
                            }));
                            if !paths.is_empty() {
                                overrides.insert((source.as_path(), specifier.as_str()), paths);
                            }
                        }
                    }
                    std::sync::Arc::new(overrides)
                });
                Some(std::sync::Arc::clone(entry))
            })
            .collect()
    }
}
