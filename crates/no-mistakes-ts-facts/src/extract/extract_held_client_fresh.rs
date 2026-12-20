use super::super::extract_held_client_helpers::awaited_connect_span;
use super::super::extract_held_client_release::release_statement;
use super::super::ImportCollector;
use oxc_ast::ast::{BindingPattern, Expression, Statement};
use oxc_span::GetSpan;

#[derive(Clone, Copy)]
pub(in crate::extract) struct Proof {
    pub(super) call: u32,
    pub(super) connect: u32,
    pub(super) release: u32,
    scope: usize,
}

fn checkout<'a>(stmt: &'a Statement<'a>, methods: &[String]) -> Option<(&'a str, u32)> {
    let Statement::VariableDeclaration(decl) = stmt else {
        return None;
    };
    let [item] = decl.declarations.as_slice() else {
        return None;
    };
    let BindingPattern::BindingIdentifier(id) = &item.id else {
        return None;
    };
    let init = item.init.as_ref()?;
    let (offset, _) = awaited_connect_span(init, methods)?;
    let Expression::AwaitExpression(wait) = init else {
        return None;
    };
    let Expression::CallExpression(call) = &wait.argument else {
        return None;
    };
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return None;
    };
    (decl.kind.is_const()
        && call.arguments.is_empty()
        && matches!(member.object, Expression::Identifier(_)))
    .then_some((id.name.as_str(), offset))
}

// No intervening user code can release or expose the first checkout. The rule
// still has to resolve its connect receiver to a pool at this exact invocation.
pub(in crate::extract) fn index(statements: &[Statement<'_>], collector: &mut ImportCollector) {
    for window in statements.windows(4) {
        let [first, second, Statement::FunctionDeclaration(helper), Statement::ExpressionStatement(site)] =
            window
        else {
            continue;
        };
        let (Some((a, left)), Some((b, right))) = (
            checkout(first, &collector.checkout_methods),
            checkout(second, &collector.checkout_methods),
        ) else {
            continue;
        };
        let Expression::AwaitExpression(wait) = &site.expression else {
            continue;
        };
        let Expression::CallExpression(call) = &wait.argument else {
            continue;
        };
        let Expression::Identifier(id) = &call.callee else {
            continue;
        };
        if !call.arguments.is_empty()
            || !helper.params.items.is_empty()
            || helper.id.as_ref().is_none_or(|h| h.name != id.name)
        {
            continue;
        }
        let Some(body) = &helper.body else { continue };
        let Some(Statement::TryStatement(block)) = body.statements.first() else {
            continue;
        };
        let Some(stmt) = block.block.body.first() else {
            continue;
        };
        let Some((name, false)) = release_statement(stmt) else {
            continue;
        };
        let connect = if name == a {
            left
        } else if name == b {
            right
        } else {
            continue;
        };
        let proof = Proof {
            call: call.span.start,
            connect,
            release: stmt.span().start,
            scope: collector.current_lexical_scope_id(),
        };
        collector.fresh_releases.insert(block.span.start, proof);
    }
}

pub(super) fn proof(statements: &[Statement<'_>], collector: &ImportCollector) -> Option<Proof> {
    let Statement::TryStatement(block) = statements.first()? else {
        return None;
    };
    let proof = *collector.fresh_releases.get(&block.span.start)?;
    let (name, _) = release_statement(block.block.body.first()?)?;
    // The helper scope is known before visiting its try block. Include
    // block bindings hoisted over the release, including local functions.
    let locals = super::super::extract_held_client_flow::statement_locals(&block.block.body);
    (collector.callee_binding_scope(name) == Some(proof.scope) && !locals.contains(&name))
        .then_some(proof)
}
