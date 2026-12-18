//! A const array built from spreads of `.map`, `.flatMap` and `.filter` over
//! closed arrays is a closed set when every callback is a pure arrow expression
//! over its own element: literals, templates of literals and closed fields, and
//! conditionals on closed fields. Anything else abstains and names the callback.
use super::{unwrap_ts_wrappers, FxHashMap};
use eval::eval;
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, ArrowFunctionExpression, BindingPattern,
    CallExpression, Expression,
};
mod alias;
mod eval;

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
}

/// The elements of a const array, with each spread resolved.
pub(super) fn array_values(array: &ArrayExpression<'_>, ctx: &Ctx<'_>) -> Result<Vec<Val>, String> {
    let mut out = Vec::new();
    for element in &array.elements {
        if let ArrayExpressionElement::SpreadElement(spread) = element {
            out.extend(spread_values(&spread.argument, ctx)?);
        } else {
            let expression = element.as_expression().ok_or("holes are not closed")?;
            out.push(eval(expression, None)?);
        }
        if out.len() > MAX_MEMBERS {
            return Err("more than 4096 members".into());
        }
    }
    Ok(out)
}

/// A spread of an array method chain. Its root array is read, never aliased:
/// callbacks build fresh values, so the root only needs to stay unmutated.
pub(super) fn chain_root<'a>(
    spread: &'a Expression<'a>,
) -> Option<&'a oxc_ast::ast::IdentifierReference<'a>> {
    let mut current = unwrap_ts_wrappers(spread);
    if !matches!(current, Expression::CallExpression(_)) {
        return None;
    }
    while let Expression::CallExpression(call) = current {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        current = unwrap_ts_wrappers(&member.object);
    }
    match current {
        Expression::Identifier(id) => Some(id),
        _ => None,
    }
}

pub(super) use alias::aliases_root;

pub(super) fn has_call_spread(array: &ArrayExpression<'_>) -> bool {
    array.elements.iter().any(|element| {
        matches!(element, ArrayExpressionElement::SpreadElement(s)
            if matches!(unwrap_ts_wrappers(&s.argument), Expression::CallExpression(_)))
    })
}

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
    let source = spread_values(&member.object, ctx)?;
    let callback = match call.arguments.as_slice() {
        [argument] => match argument.as_expression().map(unwrap_ts_wrappers) {
            Some(Expression::ArrowFunctionExpression(arrow)) => arrow,
            _ => return Err(format!("{method} callback is not an arrow function")),
        },
        _ => return Err(format!("{method} needs exactly one callback")),
    };
    let snippet = snippet(ctx.source, callback.span.start, callback.span.end);
    let mut out = Vec::new();
    for item in &source {
        let value =
            run(callback, item).map_err(|why| format!("callback {snippet} is not pure: {why}"))?;
        match (method, value) {
            ("map", value) => out.push(value),
            ("flatMap", Val::Arr(values)) => out.extend(values),
            ("flatMap", value) => out.push(value),
            (_, Val::Bool(true)) => out.push(item.clone()),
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

fn run(callback: &ArrowFunctionExpression<'_>, item: &Val) -> Result<Val, String> {
    let [param] = callback.params.items.as_slice() else {
        return Err("it does not take exactly one element parameter".into());
    };
    let BindingPattern::BindingIdentifier(name) = &param.pattern else {
        return Err("its parameter is not a plain name".into());
    };
    if callback.r#async {
        return Err("it has a block body".into());
    }
    let body = callback.body.as_expression().ok_or("it has a block body")?;
    eval(body, Some((name.name.as_str(), item)))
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
