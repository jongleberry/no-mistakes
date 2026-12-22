use super::body::BodyWalker;
use super::body_alias::resolve_tracked_expr;
use super::body_calls::walk_call;
use super::model::InventoryEffect;
use super::sql_literal::static_sql_literal;
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{
    ArrowFunctionBody, BinaryOperator, ChainElement, Expression, ObjectPropertyKind, UnaryOperator,
};

pub(super) fn walk_test_expr<'a>(walker: &mut BodyWalker<'a, '_>, expr: &'a Expression<'a>) {
    if resolve_tracked_expr(walker, expr).is_none() {
        walk_expr(walker, expr);
    }
}

pub(super) fn walk_expr<'a>(walker: &mut BodyWalker<'a, '_>, expr: &'a Expression<'a>) {
    let expr = unwrap_ts_wrappers(expr);
    match expr {
        Expression::Identifier(id) => {
            if walker.rest_name.as_deref() == Some(id.name.as_str()) {
                walker.helper.rest_used = true;
            }
            if let Some(tracked) = walker.lookup_tracked(id.name.as_str()).cloned() {
                walker.mark_unresolved(tracked.origin);
            }
        }
        Expression::AwaitExpression(awaited) => walk_expr(walker, &awaited.argument),
        Expression::UnaryExpression(unary) => {
            if !matches!(
                unary.operator,
                UnaryOperator::LogicalNot | UnaryOperator::Typeof
            ) || resolve_tracked_expr(walker, &unary.argument).is_none()
            {
                walk_expr(walker, &unary.argument);
            }
        }
        Expression::BinaryExpression(bin) => {
            let nullish_cmp = matches!(
                bin.operator,
                BinaryOperator::Equality
                    | BinaryOperator::Inequality
                    | BinaryOperator::StrictEquality
                    | BinaryOperator::StrictInequality
            ) && (is_nullish(&bin.left) || is_nullish(&bin.right));
            if nullish_cmp {
                walk_test_expr(walker, &bin.left);
                walk_test_expr(walker, &bin.right);
            } else {
                walk_expr(walker, &bin.left);
                walk_expr(walker, &bin.right);
            }
        }
        Expression::LogicalExpression(logical) => {
            walk_expr(walker, &logical.left);
            walk_expr(walker, &logical.right);
        }
        Expression::ConditionalExpression(cond) => {
            walk_test_expr(walker, &cond.test);
            walk_expr(walker, &cond.consequent);
            walk_expr(walker, &cond.alternate);
        }
        Expression::SequenceExpression(seq) => {
            for item in &seq.expressions {
                walk_expr(walker, item);
            }
        }
        Expression::CallExpression(call) => walk_call(walker, call),
        Expression::TaggedTemplateExpression(tagged) => {
            if let Some(tracked) = resolve_tracked_expr(walker, &tagged.tag) {
                let fallback_sql = tagged
                    .quasi
                    .expressions
                    .is_empty()
                    .then(|| static_sql_literal(expr, walker.ctx.options, walker.ctx.functions))
                    .flatten();
                walker.helper.effects.push(InventoryEffect::DirectSql {
                    origin: tracked.origin,
                    call_span: (tagged.span.start, tagged.span.end),
                    line: byte_offset_to_line(walker.ctx.source, tagged.span.start as usize),
                    fallback_sql,
                });
            } else {
                walk_expr(walker, &tagged.tag);
            }
            for sub in &tagged.quasi.expressions {
                walk_expr(walker, sub);
            }
        }
        Expression::NewExpression(new_expr) => {
            walk_expr(walker, &new_expr.callee);
            super::body_calls::walk_arg_list(walker, &new_expr.arguments);
        }
        Expression::StaticMemberExpression(member) => walk_expr(walker, &member.object),
        Expression::ComputedMemberExpression(member) => {
            walk_expr(walker, &member.object);
            walk_expr(walker, &member.expression);
        }
        Expression::ArrayExpression(arr) => {
            for elem in &arr.elements {
                if let Some(expr) = elem.as_expression() {
                    walk_expr(walker, expr);
                } else if let oxc_ast::ast::ArrayExpressionElement::SpreadElement(spread) = elem {
                    walk_expr(walker, &spread.argument);
                }
            }
        }
        Expression::ObjectExpression(obj) => {
            for prop in &obj.properties {
                match prop {
                    ObjectPropertyKind::ObjectProperty(prop) => walk_expr(walker, &prop.value),
                    ObjectPropertyKind::SpreadProperty(s) => walk_expr(walker, &s.argument),
                    ObjectPropertyKind::MethodProperty(m) => {
                        if let Some(body) = &m.value.body {
                            walker.walk_block_scoped(&body.statements);
                        }
                    }
                }
            }
        }
        Expression::AssignmentExpression(assign) => {
            if let oxc_ast::ast::AssignmentTarget::AssignmentTargetIdentifier(id) = &assign.left {
                if let Some(tracked) = walker.lookup_tracked(id.name.as_str()).cloned() {
                    walker.mark_unresolved(tracked.origin);
                }
            }
            walk_expr(walker, &assign.right);
        }
        Expression::TemplateLiteral(template) => {
            for sub in &template.expressions {
                walk_expr(walker, sub);
            }
        }
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::CallExpression(call) => walk_call(walker, call),
            ChainElement::StaticMemberExpression(member) => walk_expr(walker, &member.object),
            ChainElement::ComputedMemberExpression(member) => {
                walk_expr(walker, &member.object);
                walk_expr(walker, &member.expression);
            }
            _ => {}
        },
        Expression::ArrowFunctionExpression(arrow) => match &arrow.body {
            ArrowFunctionBody::FunctionBody(block) => walker.walk_block_scoped(&block.statements),
            _ => {
                if let Some(expr) = arrow.body.as_expression() {
                    walker.push_scope();
                    walk_expr(walker, expr);
                    walker.pop_scope();
                }
            }
        },
        Expression::FunctionExpression(func) => {
            if let Some(body) = &func.body {
                walker.walk_block_scoped(&body.statements);
            }
        }
        _ => {}
    }
}

fn is_nullish(expr: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::NullLiteral(_) => true,
        Expression::Identifier(id) => id.name == "undefined",
        _ => false,
    }
}
