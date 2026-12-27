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
                names.iter().any(|full| {
                    source.php_imports.contains(*full) || source.references.contains(*full)
                })
            })
        })
        .cloned()
        .collect()
}
