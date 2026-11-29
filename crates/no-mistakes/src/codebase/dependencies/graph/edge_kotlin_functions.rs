fn emit_kotlin_function_edges(
    facts: &LangFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let mut functions = std::collections::BTreeMap::new();
    for file in facts.files.values() {
        let Some(symbols) = &file.kotlin else { continue };
        for function in &symbols.functions {
            functions.entry((symbols.namespace.as_str(), function.as_str()))
                .or_insert_with(Vec::new).push(file);
        }
    }
    for file in facts.files.values() {
        let Some(symbols) = &file.kotlin else { continue };
        for call in &symbols.calls {
            let imported = symbols.imports.get(call);
            let key = imported.map_or((symbols.namespace.as_str(), call.as_str()),
                |(namespace, function)| (namespace.as_str(), function.as_str()));
            let Some(candidates) = functions.get(&key) else { continue };
            let mut candidates = candidates.iter().filter(|target| {
                imported.is_some() || same_lang_package(file, target)
            });
            if let (Some(target), None) = (candidates.next(), candidates.next()) {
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
