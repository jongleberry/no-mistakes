impl SymbolIndex {
    /// Whether any file explicitly imports `symbol` from `source` by name,
    /// static namespace member read, or through an `export *` barrel
    /// (excluding opaque whole-module loads).
    pub(crate) fn has_explicit_importers(&self, source: &Path, symbol: &str) -> bool {
        let mut visited: FxHashSet<(Arc<Path>, Arc<str>)> = fx_set();
        let mut queue: VecDeque<(Arc<Path>, Arc<str>)> = VecDeque::new();
        let start = (intern_node_path(source), intern_node_str(symbol));
        push_unvisited_symbol_pair(&mut visited, &mut queue, start);
        while let Some((file, name)) = queue.pop_front() {
            if let Some(index) = self.sources.get(&file) {
                if index
                    .by_symbol
                    .get(name.as_ref())
                    .is_some_and(|rows| !rows.is_empty())
                {
                    return true;
                }
                if index.readers.iter().any(|reader| {
                    matches!(
                        &reader.usage,
                        ModuleUse::Reads(Some(names))
                            if names.iter().any(|read| read.as_ref() == name.as_ref())
                    )
                }) {
                    return true;
                }
            }
            for (barrel, exported, _) in self.star_barrels_of(&file, &name) {
                let pair = (Arc::clone(barrel), Arc::clone(exported));
                push_unvisited_symbol_pair(&mut visited, &mut queue, pair);
            }
        }
        false
    }
}
