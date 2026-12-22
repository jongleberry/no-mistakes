use super::apply;
use super::helpers::{self, Bind};
use super::origin::{Built, Root};
use super::scope::{self, Handle};
use crate::prepared::rust_sql::{bindings::Bindings, macros, resolve};
use std::collections::BTreeMap;
use syn::ext::IdentExt;
use syn::{Expr, Lit};

mod record;
pub(super) use record::{record, Shape};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Query {
    pub starts: Vec<(u32, bool)>,
    pub binds: Vec<Option<String>>,
    pub texts: BTreeMap<u32, Vec<super::text::Text>>,
    /// The resolved SQLx function behind each query origin. `None` is a
    /// QueryBuilder execution, which has no SQLx function name.
    pub callees: BTreeMap<u32, Option<String>>,
    pub generated: BTreeMap<u32, Generated>,
    // A single known start can still compete with an unrecognized builder.
    pub unknown_alternative: bool,
    pub weakened_by_ordering_only: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Generated {
    pub end: u32,
    pub line: u32,
}

impl Query {
    pub(super) fn all_ordering_only(&self) -> bool {
        self.starts.iter().all(|&(_, ord_only)| ord_only)
    }
}

fn single(
    start: u32,
    binds: Vec<Option<String>>,
    text: Option<super::text::Text>,
    callee: Option<String>,
    ordering_only: bool,
) -> Query {
    Query {
        starts: vec![(start, ordering_only)],
        binds,
        texts: text.into_iter().map(|text| (start, vec![text])).collect(),
        callees: [(start, callee)].into_iter().collect(),
        generated: BTreeMap::new(),
        unknown_alternative: false,
        weakened_by_ordering_only: false,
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
                .map(|expr| super::text::expression(scopes, &expr, bindings, locals));
            Some(single(
                *start,
                idents(scopes, &chain.binds),
                text,
                Some(name),
                chain.cloned,
            ))
        }
        Root::Sql { .. } => None,
        Root::Call { start, path, args } => {
            if resolved(bindings, locals, path, false) {
                let name = resolve(bindings, locals, path, false)?;
                let text = args
                    .first()
                    .map(|expr| super::text::expression(scopes, expr, bindings, locals));
                return Some(single(
                    *start,
                    idents(scopes, &chain.binds),
                    text,
                    Some(name),
                    chain.cloned,
                ));
            }
            let key = path.get_ident()?.unraw().to_string();
            if locals.iter().any(|scope| scope.shadows(&key))
                || scope::lookup(scopes, &key).is_some()
            {
                return None;
            }
            let returned = helpers.get(&key)?;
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
                .map(|text| text.instantiate(scopes, args, bindings, locals));
            Some(single(
                returned.start,
                binds,
                text,
                returned.callee.clone(),
                chain.cloned || returned.ordering_only,
            ))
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
            let mut query = single(
                *start,
                binds,
                Some(builder.text.clone()),
                None,
                chain.cloned,
            );
            query.generated.insert(
                *start,
                Generated {
                    end: *end,
                    line: *line,
                },
            );
            Some(query)
        }
        Root::Local(name) => match scope::lookup(scopes, &name.unraw().to_string()) {
            Some(Handle::Query(mut query)) => {
                if chain.cloned {
                    for (_, ord_only) in &mut query.starts {
                        *ord_only = true;
                    }
                }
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
