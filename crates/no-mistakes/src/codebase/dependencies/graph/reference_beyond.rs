/// The Rust files that `file` links to in another package only along something
/// that a match by module name does not follow: the `impl` of an imported type,
/// or a module that only name resolution reached. Saved baselines keep the first
/// foreign target, so a rule that keys on it passes over these.
fn links_beyond_modules(facts: &LangFactMap, file: &LangFileFacts) -> BTreeSet<PathBuf> {
    let kind = EdgeKind::RustUse;
    let Some(packages) = compiling_packages(kind, facts, file, &[]) else {
        return BTreeSet::new();
    };
    let imports = ReferenceImports::for_kind(kind, file, facts);
    let written = Written::new(facts, file);
    let (mut by_module, mut beyond) = (BTreeSet::new(), BTreeSet::new());
    for reference in &file.references {
        for target in facts.declarations.get(reference).into_iter().flatten() {
            let Some(other) = facts.files.get(target) else {
                continue;
            };
            if file.resolved_imports.contains(target)
                || !reaches_package(kind, facts, &packages, other)
            {
                continue;
            }
            let named_module = other.module.as_deref().is_some_and(|module| {
                imports.stems.contains(&reference_stem(module))
                    || imports.open_modules.contains(module)
                    || imports.matches_reference(module, reference, false)
            });
            if named_module {
                by_module.insert(target.clone());
            } else if written.links(facts, file, other, &imports, reference) {
                beyond.insert(target.clone());
            }
        }
    }
    beyond.retain(|target| !by_module.contains(target));
    beyond
}
