use crate::fx::FxHashMap;
use oxc_ast::ast::Program;
use oxc_semantic::SemanticBuilder;
use oxc_span::GetSpan;

/// Map declarations and references to the byte offset of their value binding.
pub fn value_binding_spans(program: &Program<'_>) -> FxHashMap<u32, u32> {
    let built = SemanticBuilder::new().with_build_nodes(true).build(program);
    value_binding_spans_from_semantic(&built.semantic)
}

pub fn value_binding_spans_from_semantic(
    semantic: &oxc_semantic::Semantic<'_>,
) -> FxHashMap<u32, u32> {
    let scopes = semantic.scoping();
    let mut offsets = FxHashMap::default();
    for symbol in scopes.symbol_ids() {
        if !scopes.symbol_flags(symbol).can_be_referenced_by_value() {
            continue;
        }
        let binding = scopes.symbol_span(symbol).start;
        for declaration in scopes.symbol_redeclarations(symbol) {
            offsets.insert(declaration.span.start, binding);
        }
        for reference in scopes.get_resolved_references(symbol) {
            offsets.insert(
                semantic.nodes().kind(reference.node_id()).span().start,
                binding,
            );
        }
    }
    offsets
}
