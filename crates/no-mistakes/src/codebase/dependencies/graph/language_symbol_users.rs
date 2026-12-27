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

fn go_name_files(
    facts: &LangFactMap,
    target: &LangFileFacts,
    name: &str,
    linked: &BTreeSet<PathBuf>,
) -> BTreeSet<PathBuf> {
    let Some(declared) = target.go_names.as_ref() else {
        return BTreeSet::new();
    };
    if !declared.declarations.contains(name) {
        return BTreeSet::new();
    }
    linked
        .iter()
        .filter_map(|path| {
            let file = facts.files.get(path)?;
            let names = file.go_names.as_ref()?;
            let bare = names.references.contains(name) && !names.declarations.contains(name);
            if path.parent() == target.path.parent() && names.namespace == declared.namespace {
                return bare.then(|| path.clone());
            }
            let module = target.module.as_deref()?;
            let used = file.imports.iter().any(|import| {
                let qualifier = names
                    .go_import_aliases
                    .get(import)
                    .unwrap_or(&declared.namespace);
                let matches = match qualifier.as_str() {
                    "." => bare,
                    "_" => false,
                    _ => names
                        .go_selectors
                        .get(qualifier)
                        .is_some_and(|uses| uses.contains(name)),
                };
                matches && facts.go_modules(path, import).contains(&module)
            });
            used.then(|| path.clone())
        })
        .collect()
}
