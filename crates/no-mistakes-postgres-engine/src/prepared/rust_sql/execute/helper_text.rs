use super::helpers::{known_sql, pat_name};
use super::origin::{self, built};
use crate::prepared::rust_sql::{bindings::Bindings, macros, resolve};
use syn::{Expr, FnArg, Signature, Stmt};

// The text analysis runs over the same prelude with each parameter as an input
// handle, so a parameter reaching the helper's SQL text keeps its origin.
pub(super) fn returned_text(
    signature: &Signature,
    prefix: &[Stmt],
    expr: &Expr,
    bindings: &Bindings,
) -> (Option<super::text::Text>, Option<String>) {
    let mut scopes = vec![typed_parameters(signature)
        .into_iter()
        .map(|(index, name, ty)| {
            (
                name.clone(),
                super::scope::Handle::Input {
                    id: index as u32,
                    index,
                    name,
                    ty,
                },
            )
        })
        .collect()];
    for statement in prefix {
        super::helper_evaluate::evaluate(&mut scopes, statement, bindings, &[]);
    }
    let Some(built) = built(expr) else {
        return (None, None);
    };
    match &built.root {
        origin::Root::Sql {
            path, invocation, ..
        } if resolve(bindings, &[], path, true).is_some_and(|name| known_sql(&name)) => {
            let Some(name) = resolve(bindings, &[], path, true) else {
                return (None, None);
            };
            let text = macros::argument(&name, invocation)
                .and_then(|sql| sql)
                .map(|sql| super::text::expression(&scopes, &sql, bindings, &[]));
            (text, Some(name))
        }
        origin::Root::Call { path, args, .. }
            if resolve(bindings, &[], path, false).is_some_and(|name| known_sql(&name)) =>
        {
            let Some(name) = resolve(bindings, &[], path, false) else {
                return (None, None);
            };
            let text = args
                .first()
                .map(|expr| super::text::expression(&scopes, expr, bindings, &[]));
            (text, Some(name))
        }
        _ => (None, None),
    }
}

fn typed_parameters(signature: &Signature) -> Vec<(usize, String, super::input_type::InputType)> {
    let mut position = 0usize;
    signature
        .inputs
        .iter()
        .filter_map(|input| match input {
            FnArg::Typed(pat) => {
                let index = position;
                position += 1;
                pat_name(&pat.pat).map(|name| (index, name, super::input_type::input_type(&pat.ty)))
            }
            FnArg::Receiver(_) => None,
        })
        .collect()
}
