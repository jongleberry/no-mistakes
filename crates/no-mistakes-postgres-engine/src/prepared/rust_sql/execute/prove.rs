use super::apply;
use super::helpers::{self, Bind};
use super::origin::{Built, Root};
use super::scope::{self, Handle};
use crate::prepared::rust_sql::{bindings::Bindings, macros, resolve};
use std::collections::BTreeMap;
use syn::{Expr, Lit};

mod record;
pub(super) use record::{record, Shape};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Query {
    pub starts: Vec<u32>,
    pub binds: Vec<Option<String>>,
    pub texts: BTreeMap<u32, Vec<super::text::Text>>,
    pub generated: BTreeMap<u32, Generated>,
    // A single known start can still compete with an unrecognized builder.
    pub unknown_alternative: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Generated {
    pub end: u32,
    pub line: u32,
}

fn single(start: u32, binds: Vec<Option<String>>, text: Option<super::text::Text>) -> Query {
    Query {
        starts: vec![start],
        binds,
        texts: text.into_iter().map(|text| (start, vec![text])).collect(),
        generated: BTreeMap::new(),
        unknown_alternative: false,
    }
}

pub(super) fn origins(
    bindings: &Bindings,
    locals: &[Bindings],
    scopes: &[BTreeMap<String, Handle>],
    helpers: &BTreeMap<String, helpers::Returned>,
    chain: &Built<'_>,
) -> Option<Query> {
    match &chain.root {
        Root::Sql {
            start,
            path,
            invocation,
        } if resolved(bindings, locals, path, true) => {
            let name = resolve(bindings, locals, path, true)?;
            let text = macros::argument(&name, invocation)
                .and_then(|sql| sql)
                .map(|expr| super::text::expression(scopes, &expr));
            Some(single(*start, idents(scopes, &chain.binds), text))
        }
        Root::Sql { .. } => None,
        Root::Call { start, path, args } => {
            if resolved(bindings, locals, path, false) {
                let text = args
                    .first()
                    .map(|expr| super::text::expression(scopes, expr));
                return Some(single(*start, idents(scopes, &chain.binds), text));
            }
            let name = path.get_ident()?;
            if locals.iter().any(|scope| scope.shadows(&name.to_string()))
                || scope::lookup(scopes, &name.to_string()).is_some()
            {
                return None;
            }
            let returned = helpers.get(&name.to_string())?;
            let mut binds = returned
                .binds
                .iter()
                .map(|bind| match bind {
                    Bind::Param(index) => args
                        .iter()
                        .nth(*index)
                        .and_then(|arg| apply::identity(scopes, arg)),
                    Bind::Fixed(value) => value.clone(),
                })
                .collect::<Vec<_>>();
            binds.extend(idents(scopes, &chain.binds));
            let text = returned
                .text
                .as_ref()
                .map(|text| text.instantiate(scopes, args));
            Some(single(returned.start, binds, text))
        }
        Root::Builder {
            start,
            end,
            line,
            receiver,
        } => {
            let Some(Handle::Builder(builder)) = scope::place_handle(scopes, receiver) else {
                return None;
            };
            let mut binds = builder.text.bind_identities();
            binds.extend(idents(scopes, &chain.binds));
            let mut query = single(*start, binds, Some(builder.text.clone()));
            query.generated.insert(
                *start,
                Generated {
                    end: *end,
                    line: *line,
                },
            );
            Some(query)
        }
        Root::Local(name) => match scope::lookup(scopes, &name.to_string()) {
            Some(Handle::Query(mut query)) => {
                query.binds.extend(idents(scopes, &chain.binds));
                Some(query)
            }
            _ => None,
        },
    }
}

fn resolved(bindings: &Bindings, locals: &[Bindings], path: &syn::Path, is_macro: bool) -> bool {
    resolve(bindings, locals, path, is_macro).is_some_and(|name| helpers::known_sql(&name))
}

fn idents(scopes: &[BTreeMap<String, Handle>], binds: &[Option<&Expr>]) -> Vec<Option<String>> {
    binds
        .iter()
        .map(|bind| bind.and_then(|expr| apply::identity(scopes, expr)))
        .collect()
}

pub(super) fn origin_base(expr: &Expr) -> &Expr {
    match expr {
        Expr::Try(inner) => origin_base(&inner.expr),
        Expr::Paren(inner) => origin_base(&inner.expr),
        other => other,
    }
}

pub(super) fn literal(expr: &Expr) -> Option<String> {
    let Expr::Lit(literal) = expr else {
        return None;
    };
    let text = match &literal.lit {
        Lit::Str(value) => value.value(),
        Lit::Int(value) => value.base10_digits().to_string(),
        Lit::Bool(value) => value.value.to_string(),
        _ => return None,
    };
    Some(format!("literal:{text}"))
}
