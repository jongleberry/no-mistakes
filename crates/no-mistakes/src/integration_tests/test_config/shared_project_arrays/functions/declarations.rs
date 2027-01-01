use oxc_ast::{
    ast::{BindingPattern, Program},
    AstKind,
};
use oxc_span::{GetSpan, Span};
use std::collections::BTreeMap;

/// Index every module binding except imports. Only record a span when the
/// initializer or function body accounts for the entire declaration.
pub(super) fn collect(program: &Program<'_>) -> BTreeMap<String, Option<Span>> {
    let semantic = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let symbols = semantic.scoping();
    let mut declarations = BTreeMap::new();
    for (name, &id) in symbols.get_bindings(symbols.root_scope_id()) {
        if symbols.symbol_flags(id).is_import() {
            continue;
        }
        let span = if symbols.symbol_is_mutated(id) || !symbols.symbol_redeclarations(id).is_empty()
        {
            None
        } else {
            match semantic.nodes().kind(symbols.symbol_declaration(id)) {
                AstKind::VariableDeclarator(var)
                    if matches!(var.id, BindingPattern::BindingIdentifier(_)) =>
                {
                    var.init.as_ref().map(GetSpan::span)
                }
                AstKind::Function(f) if !f.params.has_parameter() => {
                    f.body.as_ref().map(|body| body.span)
                }
                _ => None,
            }
        };
        declarations.insert(name.to_string(), span);
    }
    declarations
}
