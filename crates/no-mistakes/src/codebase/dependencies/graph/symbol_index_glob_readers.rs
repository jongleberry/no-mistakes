impl GlobMatchInputs<'_> {
    /// The patterns of `glob` whose matches are unknown, with braces expanded:
    /// those under an alias that no tsconfig names, or all of them when the
    /// `base` or an exclusion cannot be resolved. Vite may know such an alias.
    /// A known alias is replaced first: its target may have another extension.
    /// Extraction already records a `**` pattern as computed.
    pub(crate) fn unresolved_patterns(
        &self,
        importer: &Path,
        glob: &no_mistakes_ts_facts::extract::ImportMetaGlob,
    ) -> Vec<String> {
        let tsconfig = glob_tsconfig(self, importer);
        let unresolved = unresolved_alias_inputs(self, importer, glob);
        let all = glob_rules(self, importer, &glob.patterns, glob.base.as_deref()).is_none();
        glob.patterns
            .iter()
            .filter(|pattern| !pattern.starts_with('!') && !pattern.starts_with("**"))
            .filter(|pattern| all || unresolved.iter().any(|(input, _)| input == *pattern))
            .flat_map(|pattern| {
                expand_glob_pattern(self, importer, self.root, tsconfig, pattern).map_or_else(
                    || vec![pattern.clone()],
                    |expanded| expanded.into_iter().map(|(_, raw)| raw).collect(),
                )
            })
            .flat_map(|raw| expand_braces(&raw).unwrap_or_else(|_| vec![raw]))
            .collect()
    }
}

/// `import.meta.glob` loads the modules its patterns match, so each match is a
/// reader of the module: every export, or only the `import` option's name.
/// What cannot be matched has no reader here: the reverse queries report it
/// from [`GlobMatchInputs::unresolved_patterns`].
fn insert_glob_readers(
    buckets: &mut SourceBuckets,
    intern: &mut SymbolIndexInterner,
    inputs: &GlobMatchInputs<'_>,
    importer: &Arc<Path>,
    file: &crate::codebase::ts_source::facts::TsFileFacts,
) {
    for glob in &file.namespaces.import_meta_globs {
        let Some(rules) = glob_rules(inputs, importer, &glob.patterns, glob.base.as_deref())
        else {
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
            if target == importer.as_ref() || !glob_includes(&rules, target, glob.exhaustive) {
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
