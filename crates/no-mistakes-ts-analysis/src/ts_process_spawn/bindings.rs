//! Names that are no process launcher because the code passes them in.

use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::{ast::Expression, AstKind};
use oxc_semantic::Semantic;

/// Whether `callee` is a bare name bound to a parameter, a catch parameter, a
/// loop variable or a function expression's own name. Imports, variables and
/// function declarations may wrap a real launcher, so they still count.
pub(super) fn is_passed_in(semantic: Option<&Semantic<'_>>, callee: &Expression<'_>) -> bool {
    let Some(semantic) = semantic else {
        return false;
    };
    let Expression::Identifier(ident) = unwrap_ts_wrappers(callee) else {
        return false;
    };
    let Some(symbol) = ident
        .reference_id
        .get()
        .and_then(|r| semantic.scoping().get_reference(r).symbol_id())
    else {
        return false;
    };
    let nodes = semantic.nodes();
    let declaration = semantic.scoping().symbol_declaration(symbol);
    match nodes.kind(declaration) {
        AstKind::FormalParameter(_)
        | AstKind::FormalParameterRest(_)
        | AstKind::CatchParameter(_) => true,
        AstKind::Function(function) => function.is_expression(),
        AstKind::VariableDeclarator(declarator) => {
            declarator.init.is_none()
                && matches!(
                    nodes.parent_kind(nodes.parent_id(declaration)),
                    AstKind::ForOfStatement(_) | AstKind::ForInStatement(_)
                )
        }
        _ => false,
    }
}
