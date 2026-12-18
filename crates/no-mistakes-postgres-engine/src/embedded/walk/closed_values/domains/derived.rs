//! A const array built from spreads of `.map`, `.flatMap` and `.filter` over
//! closed arrays is a closed set when every callback is a pure arrow expression
//! over its own element: literals, templates of literals and closed fields, and
//! conditionals on closed fields. Anything else abstains and names the callback.
use super::{unwrap_ts_wrappers, FxHashMap};
use bind::bind;
use eval::{eval, too_large, Env};
pub(in crate::embedded::walk) use join::join_text;
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, ArrowFunctionExpression, CallExpression, Expression,
};
mod bind;
mod chain;
mod effects;
mod eval;
mod join;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Val {
    Str(String),
    Bool(bool),
    Obj(Vec<(String, Val)>),
    Arr(Vec<Val>),
}

pub(super) type Vals = FxHashMap<String, Vec<Val>>;

/// Intermediate sets stay small; the caller applies the 64-member cap to the result.
const MAX_MEMBERS: usize = 4096;

pub(super) struct Ctx<'a> {
    pub vals: &'a Vals,
    pub source: &'a str,
    /// Set when a result may hold an object of its root array.
    pub shared: std::cell::Cell<bool>,
}

impl<'a> Ctx<'a> {
    pub fn new(vals: &'a Vals, source: &'a str) -> Self {
        Ctx {
            vals,
            source,
            shared: Default::default(),
        }
    }
}
/// The elements of a const array, with each spread resolved.
pub(super) fn array_values(array: &ArrayExpression<'_>, ctx: &Ctx<'_>) -> Result<Vec<Val>, String> {
    array_values_by_element(array, ctx, &mut Vec::new())
}

/// Like `array_values`, and `shares` gets one entry per element reached: whether
/// that element's value may hold an object of its root. An element that failed
/// counts as sharing, because evaluation stopped before it could be seen.
pub(super) fn array_values_by_element(
    array: &ArrayExpression<'_>,
    ctx: &Ctx<'_>,
    shares: &mut Vec<bool>,
) -> Result<Vec<Val>, String> {
    let mut out = Vec::new();
    for element in &array.elements {
        let before = ctx.shared.replace(false);
        let values = element_values(element, ctx);
        let shared = ctx.shared.get();
        ctx.shared.set(before || shared);
        shares.push(shared || values.is_err());
        out.extend(values?);
        if out.len() > MAX_MEMBERS {
            return Err("more than 4096 members".into());
        }
    }
    Ok(out)
}

fn element_values(element: &ArrayExpressionElement<'_>, ctx: &Ctx<'_>) -> Result<Vec<Val>, String> {
    if let ArrayExpressionElement::SpreadElement(spread) = element {
        return spread_values(&spread.argument, ctx);
    }
    let expression = element.as_expression().ok_or("holes are not closed")?;
    let env = Env {
        bound: &[],
        shared: &ctx.shared,
    };
    Ok(vec![eval(expression, env)?])
}

pub(super) use chain::{has_call_spread, join_root_start, note_spread, shared_roots, Chains};

fn spread_values(expr: &Expression<'_>, ctx: &Ctx<'_>) -> Result<Vec<Val>, String> {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => ctx
            .vals
            .get(id.name.as_str())
            .cloned()
            .ok_or_else(|| format!("{} is not a closed const array", id.name)),
        Expression::CallExpression(call) => derive(call, ctx),
        _ => Err("spread is not a name or an array method call".into()),
    }
}

fn derive(call: &CallExpression<'_>, ctx: &Ctx<'_>) -> Result<Vec<Val>, String> {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return Err("spread is not an array method call".into());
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
    let source = spread_values(&member.object, ctx).map_err(|why| match names_callback(&why) {
        true => why,
        false => format!("{why}, so {method} callback {snippet} cannot run"),
    })?;
    let mut out = Vec::new();
    for item in &source {
        let value = run(callback, item, ctx)
            .map_err(|why| format!("callback {snippet} is not pure: {why}"))?;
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
                out.push(item.clone())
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
    Ok(out)
}

fn snippet(source: &str, start: u32, end: u32) -> String {
    let text = source.get(start as usize..end as usize).unwrap_or("");
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(80) {
        Some((cut, _)) => format!("`{}…`", &line[..cut]),
        None => format!("`{line}`"),
    }
}

fn run(callback: &ArrowFunctionExpression<'_>, item: &Val, ctx: &Ctx<'_>) -> Result<Val, String> {
    let [param] = callback.params.items.as_slice() else {
        return Err("it does not take exactly one element parameter".into());
    };
    if callback.params.rest.is_some() {
        return Err("it has a rest parameter".into());
    }
    if callback.r#async {
        return Err("it has a block body".into());
    }
    let mut bound = Vec::new();
    bind(&param.pattern, item, &mut bound)?;
    let body = callback.body.as_expression().ok_or("it has a block body")?;
    eval(
        body,
        Env {
            bound: &bound,
            shared: &ctx.shared,
        },
    )
}

/// A set member as an identifier row: its string fields, or a bare string.
/// Other fields (booleans) are not columns, so reading one abstains.
fn row(value: &Val) -> Option<super::Row> {
    match value {
        Val::Str(s) => Some(super::Row::from_iter([(String::new(), s.clone())])),
        Val::Obj(fields) => Some(
            fields
                .iter()
                .filter_map(|(key, value)| match value {
                    Val::Str(s) => Some((key.clone(), s.clone())),
                    _ => None,
                })
                .collect(),
        ),
        _ => None,
    }
}

pub(super) fn rows(values: &[Val]) -> Option<super::Rows> {
    let items = values
        .iter()
        .take(64)
        .map(row)
        .collect::<Option<Vec<_>>>()?;
    (!values.is_empty()).then_some(super::Rows {
        items,
        count: values.len(),
    })
}

// A receiver error that already names a callback, not a name containing the word.
fn names_callback(why: &str) -> bool {
    why.starts_with("callback ") || why.contains(" callback ")
}
