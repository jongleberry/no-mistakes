impl ReferenceFacts<'_> {
    pub(crate) fn reverse_adjacency(&self) -> HashMap<PathBuf, BTreeSet<PathBuf>> {
        self.reverse_with_references(None)
    }

    // Swift and .NET name lookup already projected the scoped reference
    // edges. Suggested tests need only the additional imports and usings.
    pub(crate) fn reverse_with_references(
        &self,
        linked: Option<&HashMap<PathBuf, BTreeSet<PathBuf>>>,
    ) -> HashMap<PathBuf, BTreeSet<PathBuf>> {
        let mut edges = Vec::new();
        let interner = PathInterner::new();
        let mut reverse = HashMap::<PathBuf, BTreeSet<PathBuf>>::new();
        match self {
            Self::Lang(facts, import_kind, ref_kind) => {
                emit_lang_edges(facts, *import_kind, *ref_kind, &mut edges, &interner, None);
                if *ref_kind == EdgeKind::RustUse {
                    emit_mod_edges(facts, EdgeKind::RustMod, &mut edges, &interner);
                }
            }
            Self::Swift(facts) => {
                let scope = SwiftScope::new(facts);
                collect_scoped_swift_imports(facts, &mut edges, &interner, &scope, || {});
                if let Some(links) = linked {
                    reverse.clone_from(links);
                } else {
                    collect_scoped_swift_references(facts, &mut edges, &interner, &scope);
                }
            }
            Self::Php(facts) => emit_php_edges(facts, &mut edges, &interner, None),
            Self::Dotnet(facts) => {
                collect_dotnet_using_edges(facts, &mut edges, &interner);
                if let Some(links) = linked {
                    reverse.clone_from(links);
                } else {
                    collect_dotnet_reference_edges(facts, &mut edges, &interner);
                }
            }
        }
        for (from, to, _) in edges {
            if let (Some(from_path), Some(to_path)) = (from.as_file(), to.as_file()) {
                reverse
                    .entry(to_path.to_path_buf())
                    .or_default()
                    .insert(from_path.to_path_buf());
            }
        }
        reverse
    }
}
