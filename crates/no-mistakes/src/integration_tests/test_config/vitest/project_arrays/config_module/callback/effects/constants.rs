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
