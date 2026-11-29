use std::collections::BTreeSet;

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
                emit_lang_edges(facts, *import_kind, *ref_kind, &mut edges, &interner, false);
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
        edges
            .iter()
            .filter(|edge| edge.2 == kind && edge.1.as_file() == Some(declaration))
            .filter_map(|edge| edge.0.as_file().map(Path::to_path_buf))
            .collect()
    }

    pub(crate) fn reference_files(
        &self,
        declaration: &Path,
        name: &str,
        linked: &BTreeSet<PathBuf>,
    ) -> BTreeSet<PathBuf> {
        match self {
            Self::Lang(facts, _, _) => lang_name_files(facts, declaration, name, linked),
            Self::Swift(facts) => swift_name_files(facts, declaration, name, linked),
            Self::Dotnet(facts) => dotnet_name_files(facts, declaration, name, linked),
        }
    }
}

fn lang_name_files(
    facts: &LangFactMap,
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
        if reference_target_allowed(file, target, name) {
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
        if allowed.iter().any(|root| declaration.starts_with(root)) {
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
        let allowed = file
            .project
            .as_ref()
            .map(|project| dotnet_project_scope(facts, project))
            .unwrap_or_default();
        let targets = facts.declarations.get(name).cloned().unwrap_or_default();
        if scoped_dotnet_target_files(facts, &targets, &allowed).contains(declaration) {
            sources.insert(file.path.clone());
        }
    }
    sources
}
