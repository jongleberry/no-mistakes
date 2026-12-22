//! Template literal evaluation for derived const arrays, supporting local
//! module string constants and deferred imported string constants.
use super::eval::{eval, Env};
use super::Val;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, TemplateLiteral};

const MAX_INLINE_TEMPLATE_BYTES: usize = 256;
const MAX_CONST_TEMPLATE_BYTES: usize = 4096;
const MAX_DEFERRED_PARTS: usize = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StrPart {
    Lit(String),
    Import(String),
}

pub(super) fn eval_template(t: &TemplateLiteral<'_>, env: &Env<'_, '_>) -> Result<Val, String> {
    let mut parts: Vec<StrPart> = Vec::new();
    let mut has_import = false;
    let mut uses_const = false;
    let mut lit_len = 0usize;

    for (index, quasi) in t.quasis.iter().enumerate() {
        let cooked = quasi.value.cooked.ok_or("it has an invalid escape")?;
        let s = cooked.as_str().ok_or("it contains an unpaired surrogate")?;
        push_lit(&mut parts, s, &mut lit_len);
        if let Some(inner) = t.expressions.get(index) {
            if is_module_const_ref(inner, env) {
                uses_const = true;
            }
            match eval(inner, env)? {
                Val::Str(part) => push_lit(&mut parts, &part, &mut lit_len),
                Val::DeferredStr(deferred) => {
                    has_import = true;
                    uses_const = true;
                    for item in deferred {
                        match item {
                            StrPart::Lit(s) => push_lit(&mut parts, &s, &mut lit_len),
                            StrPart::Import(name) => parts.push(StrPart::Import(name)),
                        }
                    }
                }
                Val::Opaque(reason) => return Err(reason),
                _ => return Err("a template part is not a closed string".into()),
            }
        }
    }

    let limit = if uses_const {
        MAX_CONST_TEMPLATE_BYTES
    } else {
        MAX_INLINE_TEMPLATE_BYTES
    };
    if lit_len > limit {
        return Err(format!("it builds a string longer than {limit} bytes"));
    }
    if has_import {
        if parts.len() > MAX_DEFERRED_PARTS {
            return Err("it builds a template with too many imported parts".into());
        }
        return Ok(Val::DeferredStr(parts));
    }
    let text = match parts.into_iter().next() {
        Some(StrPart::Lit(s)) => s,
        _ => String::new(),
    };
    Ok(Val::Str(text))
}

fn push_lit(parts: &mut Vec<StrPart>, s: &str, lit_len: &mut usize) {
    if s.is_empty() {
        return;
    }
    *lit_len += s.len();
    if let Some(StrPart::Lit(last)) = parts.last_mut() {
        last.push_str(s);
    } else {
        parts.push(StrPart::Lit(s.to_owned()));
    }
}

fn is_module_const_ref(expr: &Expression<'_>, env: &Env<'_, '_>) -> bool {
    let Expression::Identifier(id) = unwrap_ts_wrappers(expr) else {
        return false;
    };
    let name = id.name.as_str();
    if env.elems.iter().any(|(bound, _)| bound == name) || env.ctx.is_shadowed(name) {
        return false;
    }
    env.ctx
        .const_strings
        .is_some_and(|map| map.contains_key(name))
        || env.ctx.import_names.is_some_and(|set| set.contains(name))
}

pub(super) fn expression_kind(expr: &Expression<'_>) -> &'static str {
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

pub(super) fn annotate_opaque(value: &mut Val, snippet: &str) {
    if let Val::Obj(fields) = value {
        for (_, field) in fields {
            if let Val::Opaque(why) = field {
                if !why.starts_with("callback ")
                    && !why.contains(" callback ")
                    && why != super::derive_call::EXHAUSTED
                {
                    *why = format!("callback {snippet} is not pure: {why}");
                }
            }
        }
    }
}
