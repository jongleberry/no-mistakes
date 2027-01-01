include!("rust_ref_query.rs");

pub(crate) enum ReferenceFacts<'a> {
    Lang(&'a LangFactMap, EdgeKind, EdgeKind),
    Php(&'a crate::codebase::lang_frontends::CollectedLangFacts),
    Swift(&'a crate::codebase::swift::SwiftFactMap),
    Dotnet(&'a crate::codebase::dotnet::DotnetFactMap),
}

impl ReferenceFacts<'_> {
    pub(crate) fn linked_sources_map(
        &self,
        undecided: &UndecidedSources,
        symbols: Option<&crate::codebase::lang_frontends::CorrespondenceFacts>,
    ) -> HashMap<PathBuf, BTreeSet<PathBuf>> {
        let mut edges = Vec::new();
        let interner = PathInterner::new();
        let kinds: &[EdgeKind] = match self {
            Self::Lang(facts, import_kind, ref_kind) => {
                // Only reference edges survive below. Some languages use
                // the same edge kind for both imports and references.
                emit_selected_lang_edges(
                    facts,
                    (import_kind == ref_kind).then_some(*import_kind),
                    *ref_kind,
                    &mut edges,
                    &interner,
                    symbols,
                );
                std::slice::from_ref(ref_kind)
            }
            Self::Swift(facts) => {
                collect_swift_reference_edges(facts, &mut edges, &interner);
                &[EdgeKind::SwiftReference]
            }
            Self::Php(facts) => {
                emit_php_edges(facts, &mut edges, &interner, None);
                &[EdgeKind::PhpUse, EdgeKind::PhpReference]
            }
            Self::Dotnet(facts) => {
                collect_dotnet_reference_edges(facts, &mut edges, &interner);
                &[EdgeKind::DotnetReference]
            }
        };
        let mut by_target: HashMap<PathBuf, BTreeSet<PathBuf>> = HashMap::new();
        for (from, to, edge_kind) in edges {
            if kinds.contains(&edge_kind) {
                if let (Some(src), Some(dst)) = (from.as_file(), to.as_file()) {
                    by_target
                        .entry(dst.to_path_buf())
                        .or_default()
                        .insert(src.to_path_buf());
                }
            }
        }
        for (target, sources) in undecided {
            by_target
                .entry(target.clone())
                .or_default()
                .extend(sources.iter().cloned());
        }
        by_target
    }

    pub(crate) fn reference_files(
        &self,
        declaration: &Path,
        name: &str,
        linked: &BTreeSet<PathBuf>,
        python: &mut crate::codebase::lang_frontends::PythonMethodResolver,
        symbols: Option<&crate::codebase::lang_frontends::CorrespondenceFacts>,
    ) -> BTreeSet<PathBuf> {
        match self {
            Self::Lang(facts, _, ref_kind) => {
                lang_name_files(facts, *ref_kind, declaration, name, linked, python, symbols)
            }
            Self::Php(facts) => php_name_files(facts, declaration, name, linked),
            Self::Swift(facts) => swift_name_files(facts, declaration, name, linked),
            Self::Dotnet(facts) => dotnet_name_files(facts, declaration, name, linked),
        }
    }

    pub(crate) fn reverse_adjacency(&self) -> HashMap<PathBuf, BTreeSet<PathBuf>> {
        let mut edges = Vec::new();
        let interner = PathInterner::new();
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
                collect_scoped_swift_references(facts, &mut edges, &interner, &scope);
            }
            Self::Php(facts) => emit_php_edges(facts, &mut edges, &interner, None),
            Self::Dotnet(facts) => {
                collect_dotnet_using_edges(facts, &mut edges, &interner);
                collect_dotnet_reference_edges(facts, &mut edges, &interner);
            }
        }
        let mut reverse: HashMap<PathBuf, BTreeSet<PathBuf>> = HashMap::new();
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

fn swift_name_files(
    facts: &crate::codebase::swift::SwiftFactMap,
    declaration: &Path,
    name: &str,
    linked: &BTreeSet<PathBuf>,
) -> BTreeSet<PathBuf> {
    let mut sources = BTreeSet::new();
    if !facts
        .declarations
        .get(name)
        .is_some_and(|paths| paths.contains(declaration))
    {
        return sources;
    }
    for file in linked.iter().filter_map(|path| facts.files.get(path)) {
        if file.path == declaration || !file.references.iter().any(|item| item == name) {
            continue;
        }
        // Linked pairs passed the shared Swift scope or are helper pairs within one test target.
        sources.insert(file.path.clone());
    }
    sources
}

fn dotnet_name_files(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    declaration: &Path,
    name: &str,
    linked: &BTreeSet<PathBuf>,
) -> BTreeSet<PathBuf> {
    if let Some(callers) = facts.private_callers(declaration, name) {
        return callers;
    }
    let mut sources = BTreeSet::new();
    let Some(targets) = facts
        .symbol_declarations
        .get(name)
        .or_else(|| facts.declarations.get(name))
    else {
        return sources;
    };
    if !targets.contains(declaration) {
        return sources;
    }
    let is_type_decl = facts
        .declarations
        .get(name)
        .is_some_and(|paths| paths.contains(declaration));
    if is_type_decl {
        for file in linked.iter().filter_map(|path| facts.files.get(path)) {
            if file.path == declaration || !file.references.iter().any(|item| item == name) {
                continue;
            }
            let allowed = dotnet_file_scope(facts, file);
            if scoped_dotnet_target_files(facts, targets, &allowed).contains(declaration) {
                sources.insert(file.path.clone());
            }
        }
        return sources;
    }
    let Some(owners) = facts
        .files
        .get(declaration)
        .and_then(|file| file.member_owners.get(name))
    else {
        return sources;
    };
    for file in facts.files.values() {
        if file.path == declaration
            || !owners.iter().any(|owner| {
                file.member_refs
                    .contains(&(owner.clone(), name.to_string()))
            })
        {
            continue;
        }
        let allowed = dotnet_file_scope(facts, file);
        if scoped_dotnet_target_files(facts, targets, &allowed).contains(declaration) {
            sources.insert(file.path.clone());
        }
    }
    sources
}
