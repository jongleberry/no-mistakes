use super::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast;

pub(super) fn note_declarations(
    visitor: &mut ScopeVisitor<'_>,
    declaration: &ast::VariableDeclaration<'_>,
) {
    if declaration.kind != ast::VariableDeclarationKind::Const {
        return;
    }
    for declarator in &declaration.declarations {
        let (ast::BindingPattern::BindingIdentifier(name), Some(init)) =
            (&declarator.id, &declarator.init)
        else {
            continue;
        };
        if let ast::Expression::CallExpression(call) = unwrap_ts_wrappers(init) {
            if let Some(identity) = visitor
                .lookup(name.name.as_str())
                .and_then(|binding| binding.value_identity)
            {
                visitor.promise_calls.insert(
                    identity,
                    (
                        call.span.start,
                        super::super::transaction::execution_scope(visitor),
                    ),
                );
            }
        }
    }
}

pub(super) fn note_awaited(visitor: &mut ScopeVisitor<'_>, awaited: &ast::AwaitExpression<'_>) {
    match unwrap_ts_wrappers(&awaited.argument) {
        ast::Expression::CallExpression(call) => {
            visitor.awaited_lock_helper_calls.insert(call.span.start);
        }
        ast::Expression::Identifier(id)
            if super::super::transaction::execution_unconditional(
                visitor,
                super::super::transaction::execution_scope(visitor),
            ) =>
        {
            if let Some((call, _)) = visitor
                .lookup(id.name.as_str())
                .and_then(|binding| binding.value_identity)
                .and_then(|identity| visitor.promise_calls.get(&identity))
                .copied()
                .filter(|(_, scope)| *scope == super::super::transaction::execution_scope(visitor))
            {
                visitor.awaited_lock_helper_calls.insert(call);
                for fact in &mut visitor.calls {
                    if fact.execution_range.0 == call {
                        fact.execution_awaited = true;
                    }
                }
            }
        }
        _ => {}
    }
}
