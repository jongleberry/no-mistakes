fn emit_php_edges(
    facts: &crate::codebase::lang_frontends::CollectedLangFacts,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
    correspondence: Option<&crate::codebase::lang_frontends::CorrespondenceFacts>,
) {
    if facts.php.files.is_empty() {
        return;
    }
    // Only the parser resolves class references. PhpUse disables generic short-name matching.
    emit_parsed_subject_edges(
        &facts.php,
        facts.php_subjects(),
        EdgeKind::PhpReference,
        edges,
        interner,
    );
    emit_lang_edges(
        &facts.php,
        EdgeKind::PhpUse,
        EdgeKind::PhpUse,
        edges,
        interner,
        correspondence,
    );
}

fn php_name_files(
    facts: &crate::codebase::lang_frontends::CollectedLangFacts,
    declaration: &Path,
    name: &str,
    linked: &BTreeSet<PathBuf>,
) -> BTreeSet<PathBuf> {
    let symbols = facts.php_subjects();
    let Some(target) = symbols.subject(declaration) else {
        return BTreeSet::new();
    };
    // A file edge may concern another class in the same file. Resolve a short
    // query against the declaration before comparing it with a source's names.
    let target_file = &facts.php.files[declaration];
    let name = name.to_ascii_lowercase();
    let names: Vec<_> = target
        .declarations
        .iter()
        .filter(|full| **full == name || full.rsplit('.').next() == Some(name.as_str()))
        .collect();
    linked
        .iter()
        .filter(|path| {
            symbols.subject(path).is_some_and(|source| {
                let file = &facts.php.files[path.as_path()];
                names.iter().any(|full| {
                    if let Some(targets) = facts
                        .php
                        .resolved_references
                        .get(path.as_path())
                        .and_then(|references| references.get(*full))
                    {
                        return targets.contains(declaration);
                    }
                    // Both edge kinds prefer every local declaration of this exact
                    // name. Only names absent from the app can reach another app.
                    (source.php_imports.contains(*full) || source.references.contains(*full))
                        && (same_lang_package(file, target_file)
                            || !symbols.php_declares(&file.package, full))
                })
            })
        })
        .cloned()
        .collect()
}
