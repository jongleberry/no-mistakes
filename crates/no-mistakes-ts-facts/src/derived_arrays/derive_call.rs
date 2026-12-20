use super::eval::Env;
use super::limit::too_large;
use super::{array_values_with_parent, run, snippet, Ctx, Val, MAX_MEMBERS};
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_span::GetSpan;

/// The budget error reaches the top unchanged: exhaustion is a bound on the
/// whole derivation, not impurity in whichever callback happened to hit it.
pub(super) const EXHAUSTED: &str = "the derivation expands to too many callback invocations";

/// A call the evaluator may interpret as a pure array derivation.
pub(super) fn derived_call(call: &CallExpression<'_>) -> bool {
    matches!(
        unwrap_ts_wrappers(&call.callee),
        Expression::StaticMemberExpression(member)
            if matches!(member.property.name.as_str(), "map" | "flatMap" | "filter")
    )
}

#[derive(Clone, Copy)]
enum SourceUse {
    Spread,
    Receiver,
}

pub(super) fn spread_values(
    expr: &Expression<'_>,
    ctx: &Ctx<'_>,
    parent: Option<&Env<'_, '_>>,
) -> Result<Vec<Val>, String> {
    source_values(expr, ctx, parent, SourceUse::Spread)
}

fn receiver_values(
    expr: &Expression<'_>,
    ctx: &Ctx<'_>,
    parent: Option<&Env<'_, '_>>,
) -> Result<Vec<Val>, String> {
    source_values(expr, ctx, parent, SourceUse::Receiver)
}

fn source_values(
    expr: &Expression<'_>,
    ctx: &Ctx<'_>,
    parent: Option<&Env<'_, '_>>,
    use_: SourceUse,
) -> Result<Vec<Val>, String> {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => {
            if let Some((_, value)) = parent.and_then(|env| {
                env.elems
                    .iter()
                    .rev()
                    .find(|(name, _)| name == id.name.as_str())
            }) {
                return match value {
                    Val::Arr(values) => Ok(values.clone()),
                    _ => Err(format!("{} is not an array", id.name)),
                };
            }
            ctx.reads
                .borrow_mut()
                .entry(id.span.start)
                .or_insert_with(|| id.name.to_string());
            ctx.vals
                .get(id.name.as_str())
                .cloned()
                .ok_or_else(|| format!("{} is not a closed const array", id.name))
        }
        Expression::StaticMemberExpression(_) if parent.is_some() => {
            match super::eval::place(expr, parent.ok_or("missing callback")?)? {
                Val::Arr(values) => Ok(values),
                _ => Err("the receiver field is not an array".into()),
            }
        }
        Expression::ArrayExpression(array) if matches!(use_, SourceUse::Receiver) => {
            array_values_with_parent(array, ctx, parent)
        }
        Expression::CallExpression(call) => derive_as(call, ctx, parent, use_),
        _ => Err(match use_ {
            SourceUse::Spread => "spread is not a name or an array method call".into(),
            SourceUse::Receiver => format!(
                "{} receiver {} is not a name, an array literal, or an array method call",
                expression_kind(expr),
                snippet(ctx.source, expr.span().start, expr.span().end),
            ),
        }),
    }
}

pub(super) fn derive(
    call: &CallExpression<'_>,
    ctx: &Ctx<'_>,
    parent: Option<&Env<'_, '_>>,
) -> Result<Vec<Val>, String> {
    derive_as(call, ctx, parent, SourceUse::Receiver)
}

fn derive_as(
    call: &CallExpression<'_>,
    ctx: &Ctx<'_>,
    parent: Option<&Env<'_, '_>>,
    use_: SourceUse,
) -> Result<Vec<Val>, String> {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return Err(match use_ {
            SourceUse::Spread => "spread is not an array method call".into(),
            SourceUse::Receiver => format!(
                "call expression receiver {} is not an array method call",
                snippet(ctx.source, call.span.start, call.span.end),
            ),
        });
    };
    let method = member.property.name.as_str();
    if member.optional || call.optional || !matches!(method, "map" | "flatMap" | "filter") {
        return Err(format!(
            "array method {method} is not map, flatMap or filter"
        ));
    }
    let callback = match call.arguments.as_slice() {
        [argument] => match argument.as_expression().map(unwrap_ts_wrappers) {
            Some(Expression::ArrowFunctionExpression(arrow)) => arrow,
            _ => return Err(format!("{method} callback is not an arrow function")),
        },
        _ => return Err(format!("{method} needs exactly one callback")),
    };
    let snippet = snippet(ctx.source, callback.span.start, callback.span.end);
    // The callback never runs when its array is open, but it is still named.
    let source = receiver_values(&member.object, ctx, parent).map_err(|why| {
        if names_callback(&why) || why == EXHAUSTED {
            why
        } else {
            format!("{why}, so {method} callback {snippet} cannot run")
        }
    })?;
    let mut out = Vec::new();
    for item in &source {
        // Charge the invocation before its body runs: nested chains re-enter
        // this loop per outer element, so the shared budget is the only bound
        // on their multiplied work.
        if ctx.budget.get() == 0 {
            return Err(EXHAUSTED.into());
        }
        ctx.budget.set(ctx.budget.get() - 1);
        let value = run(callback, item, ctx, parent).map_err(|why| {
            if why == EXHAUSTED {
                why
            } else {
                format!("callback {snippet} is not pure: {why}")
            }
        })?;
        if too_large(&value) {
            return Err(format!(
                "callback {snippet} builds a value that is too large"
            ));
        }
        match (method, value) {
            ("map", value) => out.push(value),
            ("flatMap", Val::Arr(values)) => out.extend(values),
            ("flatMap", value) => out.push(value),
            (_, Val::Bool(true)) => {
                ctx.shared
                    .set(ctx.shared.get() || matches!(item, Val::Obj(_) | Val::Arr(_)));
                out.push(item.clone());
            }
            (_, Val::Bool(false)) => {}
            _ => {
                return Err(format!(
                    "callback {snippet} does not return a closed boolean"
                ))
            }
        }
        if out.len() > MAX_MEMBERS {
            return Err("more than 4096 members".into());
        }
    }
    ctx.projections.borrow_mut().push(call.span.end);
    Ok(out)
}
// A receiver error that already names a callback, not a name containing the word.
fn names_callback(why: &str) -> bool {
    why.starts_with("callback ") || why.contains(" callback ")
}

fn expression_kind(expr: &Expression<'_>) -> &'static str {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(_) => "string literal",
        Expression::NumericLiteral(_) => "numeric literal",
        Expression::BooleanLiteral(_) => "boolean literal",
        Expression::NullLiteral(_) => "null literal",
        Expression::ObjectExpression(_) => "object literal",
        Expression::TemplateLiteral(_) => "template literal",
        Expression::ConditionalExpression(_) => "conditional expression",
        Expression::ChainExpression(_) => "optional chain",
        Expression::StaticMemberExpression(_) => "member expression",
        Expression::NewExpression(_) => "new expression",
        _ => "expression",
    }
}
