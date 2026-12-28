impl Names {
    pub(in super::super) fn read(
        tree: &ModModule,
        path: &Path,
        package: Option<&str>,
        root: Option<&Path>,
        source: &str,
        patch_params: BTreeSet<u32>,
    ) -> Self {
        let mut reader = Reader {
            patch_params,
            route_strings: BTreeMap::new(),
            file: Self {
                newlines: memchr::memchr_iter(b'\n', source.as_bytes()).collect(),
                ..Self::default()
            },
            postponed: false,
            annotation: false,
            definitions: BTreeMap::new(),
            called: BTreeSet::new(),
            possible: BTreeMap::new(),
            effects: BTreeMap::new(),
            has_globals: source.contains("global") && has_globals(tree),
            remaining_calls: source.len(),
            active_calls: Default::default(),
            call_names: Vec::new(),
            deferred: Vec::new(),
            exits: Vec::new(),
            scopes: vec![Scope::default()],
            path,
            package,
            root,
        };
        reader.visit_body(&tree.body);
        reader.finish_scope();
        let module = reader.scopes.pop().expect("module scope");
        reader.file.factories = module.factories;
        reader.file.alias_guards = module.guards;
        reader.file.aliases = module
            .modules
            .into_iter()
            .filter_map(|(name, module)| Some((name, module?)))
            .filter(|(_, value)| !Reader::patch_marker(value))
            .collect();
        reader.file.newlines = Vec::new();
        reader.file
    }
}
