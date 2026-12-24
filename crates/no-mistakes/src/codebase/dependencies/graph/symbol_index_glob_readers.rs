/// `import.meta.glob` loads the modules its patterns match, so each match is a
/// reader of the module: every export, or only the `import` option's name.
/// What the match cannot prove is not recorded; extraction or the unresolved
/// alias diagnostic already marks the query partial.
fn insert_glob_readers(
    buckets: &mut SourceBuckets,
    intern: &mut SymbolIndexInterner,
    inputs: &GlobMatchInputs<'_>,
    importer: &Arc<Path>,
    importer_path: &Path,
    file: &crate::codebase::ts_source::facts::TsFileFacts,
    unresolved: &mut Vec<Arc<Path>>,
) {
    for glob in &file.namespaces.import_meta_globs {
        // A negative that cannot be rooted voids the whole call, and an alias
        // no tsconfig entry names may still resolve in Vite; either way the
        // match set is unknown, so reverse results are partial.
        let rules = glob_rules(inputs, importer_path, &glob.patterns, glob.base.as_deref());
        if rules.is_none() || !unresolved_alias_inputs(inputs, importer_path, glob).is_empty() {
            unresolved.push(importer.clone());
        }
        let Some(rules) = rules else {
            continue;
        };
        let names = glob.import_name.as_deref().filter(|name| *name != "*");
        let names = names.map(|name| Box::new([intern.string(name)]) as Box<[Arc<str>]>);
        let kind = if glob.eager {
            EdgeKind::Import
        } else {
            EdgeKind::ConditionalDynamicImport
        };
        for target in inputs.graph_files.iter_visible() {
            if target == importer_path || !glob_includes(&rules, target, glob.exhaustive) {
                continue;
            }
            let reader = ModuleReader {
                file: importer.clone(),
                kind,
                usage: ModuleUse::Reads(names.clone()),
                mocked: false,
            };
            buckets
                .entry(intern.path(target))
                .or_default()
                .push(SourceBucketEntry::Reader(reader));
        }
    }
}
