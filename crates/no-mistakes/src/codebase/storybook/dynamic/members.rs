//! The names that a story reads from a module object: `ui.Badge`, `<ui.Badge />`.

use super::Taken;
use oxc_ast::{ast::Program, AstKind};
use oxc_semantic::SemanticBuilder;
use oxc_span::GetSpan;
use std::collections::HashMap;

/// A binding that holds the module object of an `import()`.
pub(super) struct Module {
    /// Where the binding is declared, which finds its symbol.
    pub(super) binding: u32,
    pub(super) source: String,
    pub(super) offset: u32,
}

/// Reads through the symbol of each binding, so another `ui` does not count.
pub(super) fn read(modules: &[Module], program: &Program<'_>) -> Vec<Taken> {
    // Most stories keep no module object, and need no scope analysis.
    if modules.is_empty() {
        return Vec::new();
    }
    let builder = SemanticBuilder::new().with_build_nodes(true);
    let semantic = builder.build(program).semantic;
    let (scoping, nodes) = (semantic.scoping(), semantic.nodes());
    let bindings: HashMap<u32, &Module> = modules.iter().map(|m| (m.binding, m)).collect();
    let mut taken = Vec::new();
    for symbol in scoping.symbol_ids() {
        let Some(module) = bindings.get(&scoping.symbol_span(symbol).start) else {
            continue;
        };
        if scoping
            .get_resolved_references(symbol)
            .any(|reference| reference.is_write())
        {
            continue;
        }
        for reference in scoping.get_resolved_references(symbol) {
            let node = reference.node_id();
            let span = nodes.kind(node).span();
            let name = match nodes.parent_kind(node) {
                AstKind::StaticMemberExpression(member) if member.object.span() == span => {
                    member.property.name.as_str()
                }
                AstKind::JSXMemberExpression(member) if member.object.span() == span => {
                    member.property.name.as_str()
                }
                _ => continue,
            };
            taken.push(Taken {
                source: module.source.clone(),
                imported: name.to_string(),
                local: None,
                offset: module.offset as usize,
            });
        }
    }
    taken
}
