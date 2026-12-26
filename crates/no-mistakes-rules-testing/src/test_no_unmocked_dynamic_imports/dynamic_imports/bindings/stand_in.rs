use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use oxc_ast::AstKind;
use oxc_semantic::{Semantic, SymbolId};

/// A private, unreferenced function declaration cannot receive the runner.
pub(super) fn unused_helper(semantic: &Semantic<'_>, id: SymbolId) -> bool {
    let scopes = semantic.scoping();
    let nodes = semantic.nodes();
    for node in nodes.ancestors(scopes.symbol_declaration(id)) {
        match node.kind() {
            AstKind::ArrowFunctionExpression(_) => return false,
            AstKind::Function(function) => {
                return matches!(nodes.parent_kind(node.id()), AstKind::Program(_))
                    && function
                        .id
                        .as_ref()
                        .and_then(|name| name.symbol_id.get())
                        .is_some_and(|id| scopes.get_resolved_reference_ids(id).is_empty());
            }
            _ => {}
        }
    }
    false
}

/// Only reject simple, self-contained stubs. Spreads, references and
/// executable bodies can forward a registration to the real runner.
pub(super) fn is_stub(object: &ObjectExpression<'_>) -> bool {
    object.properties.iter().all(|property| {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return false;
        };
        match unwrap_ts_wrappers(&property.value) {
            Expression::ArrowFunctionExpression(arrow) => {
                arrow
                    .get_function_body()
                    .is_some_and(|body| body.statements.is_empty())
                    || arrow.get_expression().is_some_and(|body| {
                        matches!(unwrap_ts_wrappers(body), Expression::Identifier(_))
                    })
            }
            Expression::FunctionExpression(function) => function
                .body
                .as_ref()
                .is_some_and(|body| body.statements.is_empty()),
            _ => false,
        }
    })
}
