
pub(crate) enum ReferenceFacts<'a> {
    Lang(&'a LangFactMap, EdgeKind, EdgeKind),
    Swift(&'a crate::codebase::swift::SwiftFactMap),
    Dotnet(&'a crate::codebase::dotnet::DotnetFactMap),
}

impl ReferenceFacts<'_> {
    pub(crate) fn linked_sources(&self, declaration: &Path) -> BTreeSet<PathBuf> {
        let mut edges = Vec::new();
        let interner = PathInterner::new();
        let kind = match self {
            Self::Lang(facts, import_kind, ref_kind) => {
                emit_lang_edges(facts, *import_kind, *ref_kind, &mut edges, &interner, None);
                *ref_kind
            }
            Self::Swift(facts) => {
                collect_swift_reference_edges(facts, &mut edges, &interner);
                EdgeKind::SwiftReference
            }
            Self::Dotnet(facts) => {
                collect_dotnet_reference_edges(facts, &mut edges, &interner);
                EdgeKind::DotnetReference
            }
        };
        let linked = edges
            .iter()
            .filter(|edge| edge.2 == kind && edge.1.as_file() == Some(declaration))
            .filter_map(|edge| edge.0.as_file().map(Path::to_path_buf));
        linked.chain(self.undecided(declaration)).collect()
    }

    /// Rust files whose use of a name in `declaration` cannot be ruled out. The
    /// symbol queries keep them, so an export in use is not reported dead.
    fn undecided(&self, declaration: &Path) -> Vec<PathBuf> {
        let Self::Lang(facts, _, EdgeKind::RustUse) = self else {
            return Vec::new();
        };
        let gaps = rust_name_gaps(facts).into_iter();
        let gaps = gaps.filter(|gap| gap.target == declaration);
        gaps.map(|gap| gap.source).collect()
    }

    pub(crate) fn reference_files(
        &self,
        declaration: &Path,
        name: &str,
        linked: &BTreeSet<PathBuf>,
    ) -> BTreeSet<PathBuf> {
        match self {
            Self::Lang(facts, _, ref_kind) => {
                lang_name_files(facts, *ref_kind, declaration, name, linked)
            }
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
                collect_swift_import_edges(facts, &mut edges, &interner);
                collect_swift_reference_edges(facts, &mut edges, &interner);
            }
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

fn lang_name_files(
    facts: &LangFactMap,
    kind: EdgeKind,
    declaration: &Path,
    name: &str,
    linked: &BTreeSet<PathBuf>,
) -> BTreeSet<PathBuf> {
    let mut sources = BTreeSet::new();
    let Some(target) = facts.files.get(declaration) else {
        return sources;
    };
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
        if reference_target_allowed(kind, facts, file, target, name)
            || rust_name_is_open(kind, facts, file, target, name)
        {
            sources.insert(file.path.clone());
        }
    }
    sources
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
        let allowed = swift_allowed_roots(facts, file);
        if allowed.iter().any(|root| declaration.starts_with(root))
            && swift_target_visible(facts, file, declaration)
        {
            sources.insert(file.path.clone());
        }
    }
    sources
}

fn dotnet_name_files(
    facts: &crate::codebase::dotnet::DotnetFactMap,
    declaration: &Path,
    name: &str,
    linked: &BTreeSet<PathBuf>,
) -> BTreeSet<PathBuf> {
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
            || !owners
                .iter()
                .any(|owner| file.member_refs.contains(&(owner.clone(), name.to_string())))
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
