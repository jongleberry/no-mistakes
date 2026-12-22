use crate::fx::FxHashMap;
use oxc_ast::ast::{BindingIdentifier, BindingPattern, Program};
use oxc_semantic::SemanticBuilder;
use oxc_span::GetSpan;

/// Visit every binding identifier declared by a destructuring or simple pattern.
pub fn for_each_bound_identifier<'a>(
    pattern: &BindingPattern<'a>,
    on_name: &mut impl FnMut(&BindingIdentifier<'a>),
) {
    match pattern {
        BindingPattern::BindingIdentifier(ident) => on_name(ident),
        BindingPattern::ObjectPattern(object) => {
            for property in &object.properties {
                for_each_bound_identifier(&property.value, on_name);
            }
            if let Some(rest) = &object.rest {
                for_each_bound_identifier(&rest.argument, on_name);
            }
        }
        BindingPattern::ArrayPattern(array) => {
            for element in array.elements.iter().filter_map(|e| e.as_binding_pattern()) {
                for_each_bound_identifier(element, on_name);
            }
            if let Some(rest) = &array.rest {
                for_each_bound_identifier(&rest.argument, on_name);
            }
        }
        BindingPattern::AssignmentPattern(assignment) => {
            for_each_bound_identifier(&assignment.left, on_name);
        }
    }
}

/// Visit every binding identifier name declared by a destructuring or simple pattern.
pub fn for_each_binding_name(pattern: &BindingPattern<'_>, on_name: &mut impl FnMut(&str)) {
    for_each_bound_identifier(pattern, &mut |ident| on_name(ident.name.as_str()));
}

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
