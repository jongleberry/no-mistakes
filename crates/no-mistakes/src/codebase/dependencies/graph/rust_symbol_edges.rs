// Use the same resolved paths as file traversal, including crate roots,
// renamed imports and #[path] modules. `named_items` already holds verified
// declarations from the module tree, including private items visible to child modules.
fn emit_rust_symbol_edges(facts: &LangFactMap, edges: &mut Vec<Edge>, interner: &PathInterner) {
    for (path, members) in &facts.rust_members {
        for (target, name) in &members.named_items {
            edges.push((
                NodeId::file_in(interner, path),
                NodeId::symbol_in(interner, target, name),
                EdgeKind::RustUse,
            ));
        }
    }
}
