impl DepGraph {
    pub fn uncertain_ruby_load(&self, file: &Path) -> bool {
        self.language_symbols.as_ref()
            .and_then(|facts| facts.ruby.files.get(file))
            .is_some_and(|facts| facts.uncertain_ruby_load)
    }

    pub fn possible_kotlin_callers(&self, path: &Path) -> impl Iterator<Item = &PathBuf> {
        self.language_symbols.as_ref().and_then(|facts| facts.kotlin_callers(path)).into_iter().flatten()
    }
    pub fn java_module_files(&self, name: &str) -> impl Iterator<Item = &Path> {
        self.language_symbols.as_ref()
            .and_then(|facts| facts.java.files_by_module.get(name))
            .into_iter()
            .flatten()
            .map(PathBuf::as_path)
    }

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
        let mut linked: BTreeSet<_> = reverse
            .reverse_neighbors(&NodeId::file(file))
            .into_iter()
            .flatten()
            .filter(|(_, edge)| **edge == kind)
            .filter_map(|(node, _)| node.as_file().map(Path::to_owned))
            .collect();
        if kind == EdgeKind::GoReference {
            add_possible_key_users(facts, file, symbol, &mut linked);
        }
        for user in lang_name_files(facts, kind, file, symbol, &linked, &mut Default::default(), None) {
            if !excluded.contains(&user) {
                direct.users.insert(NodeId::file(&user), vec![kind]);
            }
        }
    }
}

fn go_name_files(
    facts: &LangFactMap,
    target: &LangFileFacts,
    namespace: &str,
    name: &str,
    linked: &BTreeSet<PathBuf>,
) -> BTreeSet<PathBuf> {
    linked
        .iter()
        .filter_map(|path| {
            let file = facts.files.get(path)?;
            let names = file.go_names.as_ref()?;
            let bare = (names.references.contains(name) || names.go_possible_keys.contains(name))
                && !names.declarations.contains(name);
            if path.parent() == target.path.parent() && names.namespace == namespace {
                return bare.then(|| path.clone());
            }
            let module = target.module.as_deref()?;
            let used = names.go_import_aliases.iter().any(|(import, aliases)| {
                aliases
                    .iter()
                    .any(|alias| match alias.as_deref().unwrap_or(namespace) {
                        "." => bare,
                        "_" => false,
                        qualifier => names
                            .go_selectors
                            .get(qualifier)
                            .is_some_and(|uses| uses.contains(name)),
                    })
                    && facts.go_modules(path, import).contains(&module)
            });
            used.then(|| path.clone())
        })
        .collect()
}

/// A named literal may initialize a struct. Only symbol queries consider
/// these keys, since they are insufficient evidence for a file edge.
fn add_possible_key_users(
    facts: &LangFactMap,
    file: &Path,
    symbol: &str,
    linked: &mut BTreeSet<PathBuf>,
) {
    let Some(dir) = file.parent() else { return };
    let Some(target) = facts.files.get(file).and_then(|f| f.go_names.as_ref()) else {
        return;
    };
    if !target.declarations.contains(symbol) {
        return;
    }
    let siblings = facts
        .files
        .range(dir.to_owned()..)
        .take_while(|(path, _)| path.starts_with(dir));
    for (path, candidate) in siblings {
        if path.parent() == Some(dir)
            && crate::codebase::lang_frontends::go_packages::visible_from(path, file)
            && candidate.go_names.as_ref().is_some_and(|names| {
                names.namespace == target.namespace && names.go_possible_keys.contains(symbol)
            })
        {
            linked.insert(path.clone());
        }
    }
}
