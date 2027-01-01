struct SplitImports<'a> {
    context: &'a PreparedReportContext<'a>,
    resolver: &'a dyn crate::codebase::ts_resolver::ImportResolution,
    remapper: &'a crate::codebase::ts_source::FrozenPathRemapper,
}

impl SplitImports<'_> {
    // An unused type import has a file edge but no reference in the
    // function body. Include the function without inventing a graph edge.
    fn split_functions(
        &self,
        reader: &NodeId,
        owner: &NodeId,
        name: &str,
        interner: &crate::codebase::analysis_session::PathInterner,
    ) -> Vec<(NodeId, String)> {
        reader.as_file().into_iter().flat_map(|file| {
            self.context.facts.get(file)
                .and_then(|facts| facts.symbols.as_ref())
                .into_iter()
                .flat_map(|symbols| symbols.exports.iter()
                    .filter(|export| export.separate_from_type_import(symbols)))
                .map(|export| export_name(&export.kind, &export.name))
                .filter(move |symbol| local_import_export(self, file, symbol, name, owner) == Some(Relay::LocalFunction))
                .map(move |symbol| (NodeId::symbol_in(interner, file, symbol), symbol.to_string()))
        }).collect()
    }

    fn resolves_to(
        &self,
        reader: &Path,
        import: &crate::codebase::ts_symbols::NamedImport,
        owner: &Path,
    ) -> bool {
        crate::codebase::dependencies::graph::resolve_module_reads(
            (&import.source, import.import_kind()),
            reader,
            self.resolver,
            self.context.workspace,
            &self.context.graph_files,
        )
        .into_iter()
        .flatten()
        .any(|(path, _)| self.remapper.remap(&path).as_deref() == Some(owner))
    }
}

// A whole-namespace read can select either meaning of a split name. Keep
// it in the ordinary caller traversal and tell the agent what to inspect.
fn note_uncertain_readers(
    imports: &SplitImports<'_>,
    split_paths: &BTreeSet<NodeId>,
    unanalyzed: &mut Vec<UnanalyzedFile>,
) {
    let context = imports.context;
    let mut uncertain = BTreeSet::new();
    for (node, owner) in split_paths.iter().filter_map(|node| Some((node, node.as_file()?))) {
        let readers = context.graph.dependents_of_node(node).into_iter().flatten();
        for (file, facts, symbols) in readers.filter_map(|(reader, _)| {
            let file = reader.as_file()?;
            let facts = context.facts.get(file)?;
            Some((file, facts, facts.symbols.as_ref()?))
        }) {
            let unresolved = crate::codebase::dependencies::graph::symbol_module_reads(facts)
                .filter(|read| read.names.is_none() && !read.unused_namespace)
                .any(|read| {
                    symbols.imports.iter().any(|import| {
                        import.source == read.specifier && imports.resolves_to(file, import, owner)
                    })
                });
            if unresolved {
                uncertain.insert(relative_slash_path(context.root, file));
            }
        }
    }
    unanalyzed.extend(uncertain.into_iter().map(|file| UnanalyzedFile {
        file,
        reason:
            "Cannot determine whether this import reads the type or the same-named function".into(),
    }));
}
