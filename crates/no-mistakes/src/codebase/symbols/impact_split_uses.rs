struct SplitImports<'a> {
    context: &'a PreparedReportContext<'a>,
    resolver: &'a dyn crate::codebase::ts_resolver::ImportResolution,
    remapper: &'a crate::codebase::ts_source::FrozenPathRemapper,
}

impl SplitImports<'_> {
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

// Import edges describe syntax. Outside a split export a plain import may
// still read the type, or a barrel may pass on both meanings.
fn signature_entries(
    imports: &SplitImports<'_>,
    targets: &[NodeId],
    type_paths: &BTreeSet<NodeId>,
    unanalyzed: &mut Vec<UnanalyzedFile>,
) -> Vec<NodeEntry> {
    let context = imports.context;
    let mut uncertain = BTreeSet::new();
    let entries = context.graph.signature_dependents(
        targets,
        &signature_impact_edges(),
        &mut |from, to, kind| {
            if !type_paths.contains(from)
                || type_paths.contains(to)
                || matches!(kind, EdgeKind::TypeImport | EdgeKind::WorkspaceTypeImport)
            {
                return true;
            }
            let (NodeId::Symbol { file, symbol, .. }, Some(reader)) = (from, to.as_file()) else {
                return true;
            };
            if reader == file.as_ref() && matches!(to, NodeId::File(_)) {
                return false;
            }
            match split_reader(imports, reader, file.as_ref(), symbol) {
                Some(uses_type) => uses_type,
                None => {
                    uncertain.insert(relative_slash_path(context.root, reader));
                    true
                }
            }
        },
    );
    unanalyzed.extend(uncertain.into_iter().map(|file| UnanalyzedFile {
        file,
        reason:
            "Cannot determine whether this import reads the type or the same-named function".into(),
    }));
    entries
}

// Only prune a reader with a resolved value use and no erased use. A
// namespace passed on whole, for example, does not prove a value-only read.
fn split_reader(
    imports: &SplitImports<'_>,
    reader: &Path,
    owner: &Path,
    symbol: &str,
) -> Option<bool> {
    let facts = imports.context.facts.get(reader)?;
    let symbols = facts.symbols.as_ref()?;
    let names: BTreeSet<_> = symbols
        .imports
        .iter()
        .filter(|import| imports.resolves_to(reader, import, owner))
        .filter_map(|import| {
            if import.imported == "*" {
                Some(format!("{}.{symbol}", import.local))
            } else {
                (import.imported == symbol).then(|| import.local.clone())
            }
        })
        .collect();
    if imported_type_references(facts, &names).next().is_some() {
        return Some(true);
    }
    let called = facts.function_calls().iter().any(|call| {
        impact_collect_caller_helpers::matches_module_binding(call, facts)
            && legacy_call_matches_local_target(call, &names, facts)
    });
    let read = facts.symbol_references().iter().any(|reference| {
        impact_collect_caller_helpers::matches_module_binding(reference, facts)
            && matches_local_callee(&reference.callee, &names)
    });
    (called || read).then_some(false)
}
