use super::super::{Entry, Expr};
use super::readonly::{self, CallbackBody};
use super::{columns, compound, template, Scope};
use crate::embedded::unpublished_sql_text;
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, ArrowFunctionBody, CallExpression, Expression, StaticMemberExpression, UnaryOperator,
};
use oxc_span::GetSpan;

pub(super) fn lower(scope: &mut Scope<'_, '_>, expr: &Expression<'_>) -> Expr {
    let node = unwrap_ts_wrappers(expr);
    match node {
        Expression::StringLiteral(literal) => literal_text(
            scope,
            node,
            no_mistakes_ts_facts::ast::js_literal(literal).into_owned(),
        ),
        Expression::NumericLiteral(n) => Expr::Number(n.value.to_bits()),
        Expression::BooleanLiteral(literal) => Expr::Bool(literal.value),
        Expression::NullLiteral(_) => Expr::Null,
        Expression::RegExpLiteral(_) => Expr::ReadOnly(Vec::new()),
        // A constant of the module. It is a value that is not known, but no SQL.
        Expression::Identifier(ident)
            if !scope.is_declared(ident.name.as_str())
                && scope.ctx.tags.is_plain_constant(ident) =>
        {
            Expr::Num
        }
        Expression::Identifier(ident) => identifier(ident.name.as_str()),
        Expression::TemplateLiteral(literal) if literal.expressions.is_empty() => {
            match unpublished_sql_text(node) {
                Some(text) => literal_text(scope, node, text),
                None => Expr::Opaque,
            }
        }
        Expression::TemplateLiteral(literal) => template::untagged(scope, literal),
        Expression::TaggedTemplateExpression(tagged) => template::tagged(scope, tagged),
        Expression::StaticMemberExpression(_)
        | Expression::ComputedMemberExpression(_)
        | Expression::ChainExpression(_) => compound::member_expression(scope, node),
        Expression::ObjectExpression(object) => compound::object_literal(scope, object),
        Expression::ArrayExpression(array) => compound::array_literal(scope, array),
        Expression::ConditionalExpression(branch) => compound::conditional(scope, branch),
        Expression::LogicalExpression(logical) => compound::logical(scope, logical),
        Expression::UnaryExpression(unary) if unary.operator == UnaryOperator::LogicalNot => {
            Expr::Not(Box::new(lower(scope, &unary.argument)))
        }
        Expression::UnaryExpression(unary) if readonly::is_pure_unary(unary.operator) => {
            Expr::ReadOnly(vec![lower(scope, &unary.argument)])
        }
        Expression::AwaitExpression(await_expr) => {
            Expr::Await(Box::new(lower(scope, &await_expr.argument)))
        }
        Expression::NewExpression(new_expr) if !readonly::has_spread(&new_expr.arguments) => {
            Expr::Method(
                Box::new(lower(scope, &new_expr.callee)),
                arguments(scope, &new_expr.arguments),
            )
        }
        Expression::ArrowFunctionExpression(arrow) if !arrow.r#async => match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => {
                readonly::callback(scope, &arrow.params, CallbackBody::Block(body))
            }
            other => other.as_expression().map_or(Expr::Opaque, |expr| {
                readonly::callback(scope, &arrow.params, CallbackBody::Expr(expr))
            }),
        },
        Expression::FunctionExpression(func) if !func.r#async && !func.generator => {
            func.body.as_ref().map_or(Expr::Opaque, |body| {
                readonly::callback(scope, &func.params, CallbackBody::Block(body))
            })
        }
        Expression::BinaryExpression(binary) => compound::binary_expression(scope, binary),
        Expression::CallExpression(call) => call_expression(scope, call),
        _ => Expr::Opaque,
    }
}

fn identifier(name: &str) -> Expr {
    match name {
        "undefined" => Expr::Undefined,
        "arguments" => Expr::Opaque,
        name => Expr::Ident(name.to_string()),
    }
}

fn literal_text(scope: &Scope<'_, '_>, node: &Expression<'_>, text: String) -> Expr {
    Expr::Lit(RecoveredSql::literal(node, scope.ctx.source, text))
}

pub(super) fn call_expression(scope: &mut Scope<'_, '_>, call: &CallExpression<'_>) -> Expr {
    let plain = !call.optional && !readonly::has_spread(&call.arguments);
    match unwrap_ts_wrappers(&call.callee) {
        Expression::StaticMemberExpression(member)
            if member.property.name == "append" && plain && !member.optional =>
        {
            let [argument] = call.arguments.as_slice() else {
                return Expr::Opaque;
            };
            let Some(argument) = argument.as_expression() else {
                return Expr::Opaque;
            };
            let mark = scope.mark(argument.span());
            Expr::Append(
                Box::new(lower(scope, &member.object)),
                Box::new(lower(scope, argument)),
                mark,
            )
        }
        Expression::StaticMemberExpression(member)
            if member.property.name == "join"
                && plain
                && !member.optional
                && matches!(call.arguments.as_slice(), [Argument::StringLiteral(_)]) =>
        {
            let columns = columns::lower(scope, call).map(Box::new);
            let receiver = Box::new(lower(scope, &member.object));
            Expr::Join(scope.mark(call.span), call.span.end, columns, receiver)
        }
        Expression::Identifier(callee) if plain => Expr::Call(
            callee.name.to_string(),
            arguments(scope, &call.arguments),
            call.span.start,
        ),
        Expression::StaticMemberExpression(member) if plain && is_console(scope, member) => {
            let evaluated = Expr::Array(arguments(scope, &call.arguments));
            Expr::And(Box::new(evaluated), Box::new(Expr::Undefined))
        }
        Expression::StaticMemberExpression(member)
            if readonly::is_json_stringify(scope, member, call) =>
        {
            Expr::Pure(arguments(scope, &call.arguments))
        }
        Expression::StaticMemberExpression(member) => Expr::Method(
            Box::new(lower(scope, &member.object)),
            spread_arguments(scope, &call.arguments),
        ),
        _ => Expr::Opaque,
    }
}

fn arguments(scope: &mut Scope<'_, '_>, args: &[Argument<'_>]) -> Vec<Expr> {
    let args = args.iter().filter_map(Argument::as_expression);
    args.map(|argument| lower(scope, argument)).collect()
}

fn spread_arguments(scope: &mut Scope<'_, '_>, args: &[Argument<'_>]) -> Vec<Expr> {
    args.iter()
        .filter_map(|argument| match argument {
            Argument::SpreadElement(spread) => Some(&spread.argument),
            other => other.as_expression(),
        })
        .map(|argument| lower(scope, argument))
        .collect()
}

/// A method of the global `console` prints its arguments, changes none of them
/// and returns `undefined`.
fn is_console(scope: &Scope<'_, '_>, member: &StaticMemberExpression<'_>) -> bool {
    !member.optional
        && matches!(&member.object, Expression::Identifier(object)
            if object.name == "console" && !scope.is_rebound("console"))
}

/// Whether evaluating the expression can produce or hand on SQL text.
pub(super) fn contributes_sql(expr: &Expr) -> bool {
    match expr {
        Expr::Lit(_)
        | Expr::Template(..)
        | Expr::Sql(..)
        | Expr::RawSql(..)
        | Expr::Append(..)
        | Expr::Call(..) => true,
        Expr::Cond(a, b, c) => [a, b, c].into_iter().any(|e| contributes_sql(e)),
        Expr::And(a, b) | Expr::Or(a, b) | Expr::Nullish(a, b) | Expr::Add(a, b) => {
            contributes_sql(a) || contributes_sql(b)
        }
        Expr::Object(entries) => entries.iter().any(|entry| match entry {
            // A join is SQL only as a builder's own `text`; elsewhere it is
            // an ordinary list of words.
            Entry::Prop(key, value) => {
                key == "text" && (matches!(value, Expr::Join(..)) || contributes_sql(value))
            }
            Entry::Spread(value) => contributes_sql(value),
        }),
        _ => false,
    }
}
