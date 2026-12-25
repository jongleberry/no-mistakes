/// For each Rust file, the files it links to in another package only along
/// something that a match by module name does not follow: the `impl` of an
/// imported type, or a module that only name resolution reached. Saved baselines
/// keep the first foreign target, so a rule that keys on it passes over these.
pub(crate) fn links_beyond_modules(facts: &LangFactMap) -> BTreeMap<&Path, BTreeSet<PathBuf>> {
    let declarers = Declarers::new(facts);
    facts
        .files
        .values()
        .collect::<Vec<_>>()
        .par_iter()
        .map(|file| (file.path.as_path(), beyond_of(facts, &declarers, file)))
        .collect()
}

fn beyond_of(
    facts: &LangFactMap,
    declarers: &Declarers<'_>,
    file: &LangFileFacts,
) -> BTreeSet<PathBuf> {
    let kind = EdgeKind::RustUse;
    let Some(packages) = compiling_packages(kind, facts, file, &[]) else {
        return BTreeSet::new();
    };
    let imports = ReferenceImports::for_kind(kind, file, facts);
    let written = Written::new(facts, file);
    let mut by_module = crate::fx::fx_set();
    let mut beyond = crate::fx::fx_set();
    for reference in &file.references {
        for (id, other) in declarers.of(reference) {
            let named_module = other.file.module.as_deref().is_some_and(|module| {
                imports.stems.contains(&reference_stem(module))
                    || imports.open_modules.contains(module)
                    || imports.matches_reference(module, reference, false)
            });
            if named_module {
                by_module.insert(id);
            } else if reaches_package(facts, &packages, other.packages.as_deref())
                && written.links(other.file, other.members, &imports, reference)
            {
                beyond.insert(id);
            }
        }
    }
    beyond
        .into_iter()
        .filter(|id| !by_module.contains(id))
        .map(|id| declarers.files[id].file.path.clone())
        .filter(|path| !file.resolved_imports.contains(path))
        .collect()
}
