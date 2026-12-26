// A file-level Rust edge can represent several imports. Only project a symbol
// when the written path identifies one declaration in the source package.
fn emit_rust_symbol_edges(facts: &LangFactMap, edges: &mut Vec<Edge>, interner: &PathInterner) {
    for (path, members) in &facts.rust_members {
        let Some(file) = facts.files.get(path) else {
            continue;
        };
        for (module, name) in &members.local_items {
            let Some(declarations) = facts.declarations.get(name) else {
                continue;
            };
            let mut matches = facts
                .files_by_module
                .get(module)
                .into_iter()
                .flatten()
                .filter(|target| declarations.contains(*target))
                .filter(|target| {
                    facts
                        .files
                        .get(*target)
                        .is_some_and(|other| same_lang_package(file, other))
                });
            if let (Some(target), None) = (matches.next(), matches.next()) {
                if target != path {
                    edges.push((
                        NodeId::file_in(interner, path),
                        NodeId::symbol_in(interner, target, name),
                        EdgeKind::RustUse,
                    ));
                }
            }
        }
    }
}
