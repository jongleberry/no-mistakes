impl DepGraph {
    fn add_language_users(
        &self,
        file: &Path,
        symbol: &str,
        allowed: Option<&HashSet<EdgeKind>>,
        excluded: &HashSet<PathBuf>,
        direct: &mut SymbolImporters,
    ) {
        let Some(native) = &self.language_symbols else {
            return;
        };
        let (facts, kind) = if native.python.files.contains_key(file) {
            (&native.python, EdgeKind::PythonReference)
        } else if native.go.files.contains_key(file) {
            (&native.go, EdgeKind::GoReference)
        } else {
            return;
        };
        if allowed.is_some_and(|filter| !filter.contains(&kind)) {
            return;
        }
        let reverse = self.traversal_edges().reverse_view();
        let linked = reverse
            .reverse_neighbors(&NodeId::file(file))
            .into_iter()
            .flatten()
            .filter(|(_, edge)| **edge == kind)
            .filter_map(|(node, _)| node.as_file().map(Path::to_owned))
            .collect();
        for user in lang_name_files(facts, kind, file, symbol, &linked) {
            if !excluded.contains(&user) {
                direct.users.insert(NodeId::file(&user), vec![kind]);
            }
        }
    }
}
