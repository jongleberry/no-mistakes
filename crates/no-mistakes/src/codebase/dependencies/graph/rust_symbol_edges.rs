// Use the same resolved paths as file traversal, including crate roots,
// renamed imports and #[path] modules. Only expose indexed declarations.
fn emit_rust_symbol_edges(facts: &LangFactMap, edges: &mut Vec<Edge>, interner: &PathInterner) {
    for (path, members) in &facts.rust_members {
        for (target, name) in &members.named_items {
            if facts
                .declarations
                .get(name)
                .is_some_and(|files| files.contains(target))
            {
                edges.push((
                    NodeId::file_in(interner, path),
                    NodeId::symbol_in(interner, target, name),
                    EdgeKind::RustUse,
                ));
            }
        }
    }
}
