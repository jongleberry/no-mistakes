//! Names that no statement can change in a way a config field would see.
use super::super::objects::config_root::{node_function, node_module};
use super::Ctx;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

const NODE_NAMES: &[&str] = &["process", "require", "__dirname", "__filename"];

/// Whether giving this name to a call, or writing to it, changes no config field.
pub(in super::super) fn is_constant(name: &str, ctx: &Ctx<'_, '_>) -> bool {
    constant_name(name, ctx, ctx.bindings.len())
}

fn constant_name(name: &str, ctx: &Ctx<'_, '_>, names_left: usize) -> bool {
    if let Some(import) = ctx.imports.get(name) {
        return matches!(node_module(import), "path" | "url" | "process");
    }
    match ctx.bindings.get(name) {
        Some(value) => {
            names_left > 0
                && !ctx.reassigned.contains(name)
                && is_primitive(value, ctx, names_left - 1)
        }
        // No value read from `process` is ever proven, so a write to it hides none.
        None => !ctx.functions.contains_key(name) && NODE_NAMES.contains(&name),
    }
}

/// Whether the value is a string, a number or the like. A call receives a copy of
/// it, so only a new assignment changes the name that holds it.
fn is_primitive(value: &Expression<'_>, ctx: &Ctx<'_, '_>, names_left: usize) -> bool {
    let primitive = |value| is_primitive(value, ctx, names_left);
    match unwrap_ts_wrappers(value) {
        Expression::StringLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::TemplateLiteral(_)
        | Expression::BinaryExpression(_)
        | Expression::UnaryExpression(_) => true,
        Expression::Identifier(name) if name.name == "undefined" => true,
        Expression::Identifier(name) => constant_name(name.name.as_str(), ctx, names_left),
        Expression::ConditionalExpression(choice) => {
            primitive(&choice.consequent) && primitive(&choice.alternate)
        }
        Expression::LogicalExpression(logical) => {
            primitive(&logical.left) && primitive(&logical.right)
        }
        Expression::StaticMemberExpression(member)
            if matches!(member.object, Expression::ImportMeta(_)) =>
        {
            matches!(
                member.property.name.as_str(),
                "url" | "dirname" | "filename"
            )
        }
        Expression::CallExpression(call) => {
            node_function(&call.callee, ctx).is_some() || is_process(&call.callee, ctx)
        }
        _ => is_process(value, ctx),
    }
}

/// `process`, or a member of it such as `process.env.CI`.
pub(super) fn is_process(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    match unwrap_ts_wrappers(value) {
        Expression::Identifier(name) => {
            // A local value called `process` is not Node's.
            name.name == "process"
                && !ctx.bindings.contains_key("process")
                && constant_name("process", ctx, 0)
        }
        Expression::StaticMemberExpression(member) => is_process(&member.object, ctx),
        Expression::ComputedMemberExpression(member) => is_process(&member.object, ctx),
        _ => false,
    }
}

/// Whether an argument expression cannot carry or mutate shared state.
pub(super) fn is_pure_argument(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    pure_argument(value, ctx, ctx.bindings.len())
}

fn pure_argument(value: &Expression<'_>, ctx: &Ctx<'_, '_>, names_left: usize) -> bool {
    let expr = unwrap_ts_wrappers(value);
    expr.is_literal()
        || pure_atom(expr, ctx, names_left)
        || pure_operator(expr, ctx, names_left)
        || pure_call(expr, ctx, names_left)
}

fn pure_atom(expr: &Expression<'_>, ctx: &Ctx<'_, '_>, names_left: usize) -> bool {
    match expr {
        Expression::Identifier(id) => {
            id.name == "undefined" || constant_name(id.name.as_str(), ctx, names_left)
        }
        Expression::StaticMemberExpression(member) => {
            is_import_meta_location(member) || is_static_process(expr, ctx)
        }
        Expression::ComputedMemberExpression(member) => {
            is_static_process(&member.object, ctx)
                && pure_argument(&member.expression, ctx, names_left)
        }
        _ => false,
    }
}

fn is_import_meta_location(member: &oxc_ast::ast::StaticMemberExpression<'_>) -> bool {
    matches!(member.object, Expression::ImportMeta(_))
        && matches!(
            member.property.name.as_str(),
            "url" | "dirname" | "filename"
        )
}

fn pure_operator(expr: &Expression<'_>, ctx: &Ctx<'_, '_>, names_left: usize) -> bool {
    let pure = |inner| pure_argument(inner, ctx, names_left);
    match expr {
        Expression::TemplateLiteral(template) => template.expressions.iter().all(pure),
        Expression::BinaryExpression(binary) => pure(&binary.left) && pure(&binary.right),
        Expression::LogicalExpression(logical) => pure(&logical.left) && pure(&logical.right),
        Expression::UnaryExpression(unary) => {
            unary.operator != oxc_ast::ast::UnaryOperator::Delete && pure(&unary.argument)
        }
        _ => false,
    }
}

fn pure_call(expr: &Expression<'_>, ctx: &Ctx<'_, '_>, names_left: usize) -> bool {
    let Expression::CallExpression(call) = expr else {
        return false;
    };
    let pure = |inner| pure_argument(inner, ctx, names_left);
    (node_function(&call.callee, ctx).is_some() || is_static_process(&call.callee, ctx))
        && call
            .arguments
            .iter()
            .all(|arg| arg.as_expression().is_some_and(pure))
}

/// `process` and static member chains only, so computed keys stay checked for side effects.
fn is_static_process(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    match unwrap_ts_wrappers(value) {
        Expression::Identifier(name) => {
            name.name == "process"
                && !ctx.bindings.contains_key("process")
                && constant_name("process", ctx, 0)
        }
        Expression::StaticMemberExpression(member) => is_static_process(&member.object, ctx),
        _ => false,
    }
}
