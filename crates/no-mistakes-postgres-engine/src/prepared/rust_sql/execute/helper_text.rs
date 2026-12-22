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
    // Each local query keeps its text and callee from the point it is built,
    // so a tail that is only the local still resolves.
    let mut queries: std::collections::BTreeMap<String, (Option<super::text::Text>, String)> =
        std::collections::BTreeMap::new();
    for statement in prefix {
        if let Stmt::Local(local) = statement {
            if let (Some(name), Some(init)) = (pat_name(&local.pat), local.init.as_ref()) {
                if let Some(found) = query_text(&scopes, &init.expr, bindings, &queries, 0) {
                    queries.insert(name, found);
                }
            }
        }
        super::helper_evaluate::evaluate(&mut scopes, statement, bindings, &[]);
    }
    return query_text(&scopes, expr, bindings, &queries, 0)
        .map(|(text, name)| (text, Some(name)))
        .unwrap_or((None, None));

    fn query_text(
        scopes: &[std::collections::BTreeMap<String, super::scope::Handle>],
        expr: &Expr,
        bindings: &Bindings,
        queries: &std::collections::BTreeMap<String, (Option<super::text::Text>, String)>,
        depth: usize,
    ) -> Option<(Option<super::text::Text>, String)> {
        if depth > 8 {
            return None;
        }
        let built = built(expr)?;
        match &built.root {
            origin::Root::Sql {
                path, invocation, ..
            } => {
                let name = resolve(bindings, &[], path, true)?;
                if !known_sql(&name) {
                    return None;
                }
                let text = macros::argument(&name, invocation)
                    .and_then(|sql| sql)
                    .map(|sql| super::text::expression(scopes, &sql, bindings, &[]));
                Some((text, name))
            }
            origin::Root::Call { path, args, .. } => {
                let name = resolve(bindings, &[], path, false)?;
                if !known_sql(&name) {
                    return None;
                }
                let text = args
                    .first()
                    .map(|expr| super::text::expression(scopes, expr, bindings, &[]));
                Some((text, name))
            }
            origin::Root::Local(local) => {
                if let Some(found) = queries.get(&local.to_string()) {
                    return Some(found.clone());
                }
                // A local chain (`let q2 = q1`) resolves through the same map.
                None
            }
            _ => None,
        }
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
