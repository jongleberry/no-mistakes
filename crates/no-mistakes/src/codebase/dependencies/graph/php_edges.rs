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
    emit_php_value_reference_edges(&facts.php, facts.php_subjects(), edges, interner);
    emit_lang_edges(
        &facts.php,
        EdgeKind::PhpUse,
        EdgeKind::PhpUse,
        edges,
        interner,
        correspondence,
    );
}

fn emit_php_value_reference_edges(
    facts: &LangFactMap,
    symbols: &crate::codebase::lang_frontends::CorrespondenceFacts,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let mut func_decls: std::collections::BTreeMap<&str, Vec<&PathBuf>> = Default::default();
    let mut const_decls: std::collections::BTreeMap<&str, Vec<&PathBuf>> = Default::default();
    for (file, subject) in files_with_subjects(facts, symbols) {
        for name in &subject.php_function_declarations {
            func_decls.entry(name.as_str()).or_default().push(&file.path);
        }
        for name in &subject.php_const_declarations {
            const_decls.entry(name.as_str()).or_default().push(&file.path);
        }
    }
    for (file, subject) in files_with_subjects(facts, symbols) {
        emit_php_values(facts, file, &subject.php_function_references, &subject.php_function_fallbacks, &func_decls, edges, interner);
        emit_php_values(facts, file, &subject.php_const_references, &subject.php_const_fallbacks, &const_decls, edges, interner);
    }
}

fn emit_php_values(
    facts: &LangFactMap,
    file: &crate::codebase::lang_frontends::LangFileFacts,
    refs: &BTreeSet<String>,
    fallbacks: &std::collections::BTreeMap<String, String>,
    decls: &std::collections::BTreeMap<&str, Vec<&PathBuf>>,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    // Runtime loading decides which declaration exists. Prefer local files
    // independently for each candidate of an unqualified read or call.
    for name in refs.iter().chain(fallbacks.keys()).chain(fallbacks.values()) {
        let Some(targets) = decls.get(name.as_str()) else { continue };
        let local = |path: &&PathBuf| same_lang_package(file, &facts.files[*path]);
        let has_local = targets.iter().any(local);
        let scoped = targets.iter().copied().filter(|path| !has_local || local(path));
        push_file_edges(edges, &file.path, scoped, EdgeKind::PhpReference, interner);
    }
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
