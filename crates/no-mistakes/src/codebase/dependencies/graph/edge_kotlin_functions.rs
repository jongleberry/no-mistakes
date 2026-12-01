fn emit_kotlin_function_edges(
    facts: &LangFactMap,
    correspondence: &crate::codebase::lang_frontends::CorrespondenceFacts,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let mut functions = std::collections::BTreeMap::new();
    for file in facts.files.values() {
        let Some(symbols) = correspondence.kotlin(&file.path) else {
            continue;
        };
        for function in &symbols.functions {
            functions
                .entry((symbols.namespace.as_str(), function.as_str()))
                .or_insert_with(Vec::new)
                .push(file);
        }
    }
    for file in facts.files.values() {
        let Some(symbols) = correspondence.kotlin(&file.path) else {
            continue;
        };
        for call in &symbols.calls {
            let imported = symbols.imports.get(call);
            let key = imported.map_or(
                (symbols.namespace.as_str(), call.as_str()),
                |(namespace, function)| (namespace.as_str(), function.as_str()),
            );
            let own = functions.get(&key).filter(|candidates| {
                imported.is_some()
                    || candidates
                        .iter()
                        .any(|target| same_lang_package(file, target))
            });
            let starred: Vec<_> = if own.is_some() || imported.is_some() {
                Vec::new()
            } else {
                symbols
                    .star_imports
                    .iter()
                    .filter_map(|namespace| functions.get(&(namespace.as_str(), call.as_str())))
                    .flatten()
                    .copied()
                    .collect()
            };
            let candidates: Vec<_> = own.into_iter().flatten().copied().chain(starred).collect();
            for target in candidates.iter().filter(|target| {
                imported.is_some() || own.is_none() || same_lang_package(file, target)
            }) {
                if target.path != file.path {
                    edges.push((
                        NodeId::file_in(interner, &file.path),
                        NodeId::file_in(interner, &target.path),
                        EdgeKind::KotlinReference,
                    ));
                }
            }
        }
    }
}
