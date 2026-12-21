//! A const array built from spreads of `.map`, `.flatMap` and `.filter` over
//! closed arrays is a closed set when every callback is a pure arrow expression
//! over its own element: literals, templates of literals and closed fields, and
//! conditionals on closed fields. Anything else abstains and names the callback.
use crate::fx::FxHashMap;
use crate::syntax_helpers::unwrap_ts_wrappers;
use bind::bind;
use derive_call::spread_values;
use eval::{child_env, eval, root_env, Env};
use oxc_ast::ast::{ArrayExpression, ArrayExpressionElement, ArrowFunctionExpression, Expression};
use std::cell::Cell;
use std::rc::Rc;
mod bind;
mod derive_call;
mod eval;
mod limit;

#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Str(String),
    Bool(bool),
    Num(f64),
    Obj(Vec<(String, Val)>),
    Arr(Vec<Val>),
}

pub type Vals = FxHashMap<String, Vec<Val>>;

/// Intermediate sets stay small; the caller applies the 64-member cap to the result.
const MAX_MEMBERS: usize = 4096;

/// Callback invocations one evaluation may make across every nested chain.
/// Nested derivations re-evaluate their inner chain per outer element, so a
/// few `flatMap` levels over a full closed set multiply into more invocations
/// than a manifest load may spend even when every result is empty.
const MAX_INVOCATIONS: usize = 65_536;

pub struct Ctx<'a> {
    vals: &'a Vals,
    projections: std::cell::RefCell<Vec<u32>>,
    reads: std::cell::RefCell<FxHashMap<u32, String>>,
    source: &'a str,
    /// Set when a result may hold an object of its root array.
    shared: Cell<bool>,
    /// Invocations left before the evaluation is too large to finish.
    budget: Cell<usize>,
}

impl<'a> Ctx<'a> {
    pub fn take_projection_ends(&self) -> Vec<u32> {
        self.projections.take()
    }
    /// Module receivers reached during evaluation, excluding callback bindings.
    pub fn receiver_reads(self) -> impl Iterator<Item = (u32, String)> {
        self.reads.into_inner().into_iter()
    }
    pub fn new(vals: &'a Vals, source: &'a str) -> Self {
        Self {
            vals,
            projections: Default::default(),
            reads: Default::default(),
            source,
            shared: Default::default(),
            budget: Cell::new(MAX_INVOCATIONS),
        }
    }
}

/// The elements of a const array, with each spread resolved.
pub fn array_values(array: &ArrayExpression<'_>, ctx: &Ctx<'_>) -> Result<Vec<Val>, String> {
    array_values_in(array, ctx, None, &mut Vec::new())
}

/// The elements of any closed array expression, with each spread resolved.
pub fn expression_values(expr: &Expression<'_>, ctx: &Ctx<'_>) -> Result<Vec<Val>, String> {
    match unwrap_ts_wrappers(expr) {
        Expression::ArrayExpression(array) => array_values(array, ctx),
        _ => spread_values(expr, ctx, None),
    }
}

/// Like `array_values`, and `shares` gets one entry per element reached: whether
/// that element's value may hold an object of its root. An element that failed
/// counts as sharing, because evaluation stopped before it could be seen.
pub fn array_values_by_element(
    array: &ArrayExpression<'_>,
    ctx: &Ctx<'_>,
    shares: &mut Vec<bool>,
) -> Result<Vec<Val>, String> {
    array_values_in(array, ctx, None, shares)
}

fn array_values_with_parent(
    array: &ArrayExpression<'_>,
    ctx: &Ctx<'_>,
    parent: Option<&Env<'_, '_>>,
) -> Result<Vec<Val>, String> {
    let before = ctx.shared.get();
    let values = array_values_in(array, ctx, parent, &mut Vec::new());
    ctx.shared.set(before);
    values
}

fn array_values_in(
    array: &ArrayExpression<'_>,
    ctx: &Ctx<'_>,
    parent: Option<&Env<'_, '_>>,
    shares: &mut Vec<bool>,
) -> Result<Vec<Val>, String> {
    let mut out = Vec::new();
    for element in &array.elements {
        let before = ctx.shared.replace(false);
        let values = element_values(element, ctx, parent);
        let shared_data = ctx.shared.get();
        ctx.shared.set(before || shared_data);
        shares.push(shared_data || values.is_err());
        out.extend(values?);
        if out.len() > MAX_MEMBERS {
            return Err("more than 4096 members".into());
        }
    }
    Ok(out)
}

fn element_values(
    element: &ArrayExpressionElement<'_>,
    ctx: &Ctx<'_>,
    parent: Option<&Env<'_, '_>>,
) -> Result<Vec<Val>, String> {
    if let ArrayExpressionElement::SpreadElement(spread) = element {
        return spread_values(&spread.argument, ctx, parent);
    }
    let expression = element.as_expression().ok_or("holes are not closed")?;
    let env = parent.map_or_else(
        || root_env(ctx),
        |parent| Env {
            elems: Rc::clone(&parent.elems),
            ctx,
        },
    );
    Ok(vec![closed_output(eval(expression, &env)?)?])
}

fn snippet(source: &str, start: u32, end: u32) -> String {
    let text = source.get(start as usize..end as usize).unwrap_or("");
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(80) {
        Some((cut, _)) => format!("`{}…`", &line[..cut]),
        None => format!("`{line}`"),
    }
}

fn run(
    callback: &ArrowFunctionExpression<'_>,
    item: &Val,
    ctx: &Ctx<'_>,
    parent: Option<&Env<'_, '_>>,
) -> Result<Val, String> {
    let [param] = callback.params.items.as_slice() else {
        return Err("it does not take exactly one element parameter".into());
    };
    if callback.params.rest.is_some() {
        return Err("it has a rest parameter".into());
    }
    if callback.r#async {
        return Err("it has a block body".into());
    }
    let mut bindings = Vec::new();
    bind(&param.pattern, item, &mut bindings)?;
    let body = callback.body.as_expression().ok_or("it has a block body")?;
    closed_output(eval(body, &child_env(parent, bindings, ctx))?)
}

/// Numbers may decide a comparison inside a callback, but a number is not a
/// string identifier or object row, so one cannot be a projected member.
fn closed_output(value: Val) -> Result<Val, String> {
    if numeric_output(&value) {
        return Err("it uses syntax that is not a closed value".into());
    }
    Ok(value)
}

fn numeric_output(value: &Val) -> bool {
    match value {
        Val::Num(_) => true,
        Val::Arr(values) => values.iter().any(numeric_output),
        _ => false,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod errors_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod operators_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod positive_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod shapes_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
