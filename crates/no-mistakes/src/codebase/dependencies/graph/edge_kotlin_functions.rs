fn emit_kotlin_function_edges(
    facts: &LangFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let mut functions = std::collections::BTreeMap::new();
    for file in facts.files.values() {
        let Some(symbols) = &file.kotlin else { continue };
        for function in &symbols.functions {
            functions.entry((file.package.as_deref(), symbols.namespace.as_str(), function.as_str()))
                .or_insert_with(Vec::new).push(&file.path);
        }
    }
    for file in facts.files.values() {
        let Some(symbols) = &file.kotlin else { continue };
        for call in symbols.calls.difference(&symbols.imported_names) {
            let key = (file.package.as_deref(), symbols.namespace.as_str(), call.as_str());
            if let Some([target]) = functions.get(&key).map(Vec::as_slice) {
                if *target != &file.path {
                    edges.push((
                        NodeId::file_in(interner, &file.path),
                        NodeId::file_in(interner, target),
                        EdgeKind::KotlinReference,
                    ));
                }
            }
        }
    }
}
