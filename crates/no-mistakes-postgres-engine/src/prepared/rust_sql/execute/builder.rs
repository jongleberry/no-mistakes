//! SQLx `QueryBuilder` composition tracked separately from pushed bind values.
use super::scope::{self, Handle};
use super::text;
use crate::prepared::rust_sql::{bindings::Bindings, resolve};
use std::collections::BTreeMap;
use syn::ext::IdentExt;
use syn::{Expr, Path};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Builder {
    pub text: text::Text,
}

pub(super) fn new(
    bindings: &Bindings,
    locals: &[Bindings],
    scopes: &[BTreeMap<String, Handle>],
    expr: &Expr,
) -> Option<Builder> {
    let Expr::Call(call) = super::place::peel_paren(expr) else {
        return None;
    };
    let path = super::super::callee::path(&call.func)?;
    if !constructor_path(bindings, locals, path) {
        return None;
    }
    let text = call
        .args
        .first()
        .map(|arg| text::expression(scopes, arg, bindings, locals))
        .unwrap_or_default();
    Some(Builder { text })
}

fn constructor_path(bindings: &Bindings, locals: &[Bindings], path: &Path) -> bool {
    let mut segments: Vec<_> = path.segments.iter().collect();
    if segments.last().is_none_or(|segment| segment.ident != "new") {
        return false;
    }
    segments.pop();
    if segments.is_empty() || segments.len() > 2 {
        return false;
    }
    let mut ty = Path {
        leading_colon: path.leading_colon.as_ref().map(|_| Default::default()),
        segments: syn::punctuated::Punctuated::new(),
    };
    for segment in segments {
        ty.segments.push(syn::PathSegment {
            ident: segment.ident.clone(),
            arguments: syn::PathArguments::None,
        });
    }
    resolve(bindings, locals, &ty, false).is_some_and(|name| name == "QueryBuilder")
}

pub(super) struct PushChain<'a> {
    pub name: String,
    pub actions: Vec<&'a syn::ExprMethodCall>,
}

/// Collect a chain such as `builder.push(sql).push_bind(value)` outermost first.
/// The returned receiver must already be a builder; otherwise ordinary traversal handles it.
pub(super) fn push_chain<'a>(
    scopes: &[BTreeMap<String, Handle>],
    call: &'a syn::ExprMethodCall,
) -> Option<PushChain<'a>> {
    if !push_method(call) {
        return None;
    }
    let mut actions = vec![call];
    let mut receiver = &call.receiver;
    while let Expr::MethodCall(inner) = super::place::peel_paren(receiver) {
        if !push_method(inner) {
            break;
        }
        actions.push(inner);
        receiver = &inner.receiver;
    }
    let name = scope::moved_name(receiver)?;
    if !matches!(scope::lookup(scopes, &name), Some(Handle::Builder(_))) {
        return None;
    }
    actions.reverse();
    Some(PushChain { name, actions })
}

pub(super) fn apply_push_chain(
    scopes: &mut [BTreeMap<String, Handle>],
    chain: &PushChain<'_>,
    bindings: &Bindings,
    locals: &[Bindings],
) {
    let Some(Handle::Builder(builder)) = scope::lookup(scopes, &chain.name) else {
        return;
    };
    let mut builder = builder.clone();
    push_onto(&mut builder, scopes, &chain.actions, bindings, locals);
    scope::replace(scopes, &chain.name, Handle::Builder(builder));
}

fn push_onto(
    builder: &mut Builder,
    scopes: &[BTreeMap<String, Handle>],
    actions: &[&syn::ExprMethodCall],
    bindings: &Bindings,
    locals: &[Bindings],
) {
    for call in actions {
        let argument = call.args.first().expect("push methods have one argument");
        if call.method == "push" {
            builder
                .text
                .append(text::expression(scopes, argument, bindings, locals));
        } else {
            let identity = super::apply::identity(scopes, argument);
            builder.text.push_bind(identity);
        }
    }
}

/// The builder that `build()` is called on: a tracked name or a constructor,
/// optionally followed by a push chain. The chain is applied to a copy.
///
/// An execution is proven before the visitor runs its pushes, while a saved
/// query is classified afterwards. `pushed` says the visitor has already
/// written a named builder's pushes to its slot, so they are not added twice.
/// A temporary builder has no slot, so its pushes are always applied here.
pub(super) fn receiver(
    scopes: &[BTreeMap<String, Handle>],
    bindings: &Bindings,
    locals: &[Bindings],
    expr: &Expr,
    pushed: bool,
) -> Option<Builder> {
    let mut actions = Vec::new();
    let mut root = expr;
    while let Expr::MethodCall(call) = super::place::peel_paren(root) {
        if !push_method(call) {
            break;
        }
        actions.push(call);
        root = &call.receiver;
    }
    actions.reverse();
    let named = scope::moved_name(root);
    let (mut builder, apply) = match scope::place_handle(scopes, root) {
        // The visitor only writes pushes through a plain name.
        Some(Handle::Builder(builder)) if actions.is_empty() || named.is_some() => {
            (builder, !pushed)
        }
        Some(_) => return None,
        None => (new(bindings, locals, scopes, root)?, true),
    };
    if apply {
        push_onto(&mut builder, scopes, &actions, bindings, locals);
    }
    Some(builder)
}

/// The `QueryBuilder` methods that turn the composed text into a query:
/// `build` and its typed row and scalar forms, with or without a turbofish.
pub(super) fn finishes(call: &syn::ExprMethodCall) -> bool {
    call.args.is_empty()
        && matches!(
            call.method.unraw().to_string().as_str(),
            "build" | "build_query_as" | "build_query_scalar"
        )
}

fn push_method(call: &syn::ExprMethodCall) -> bool {
    matches!(call.method.to_string().as_str(), "push" | "push_bind") && call.args.len() == 1
}

pub(super) fn visit_method_call(flow: &mut super::Flow<'_>, call: &syn::ExprMethodCall) {
    if flow.in_fn && !flow.dead {
        if let Some(chain) = push_chain(&flow.scopes, call) {
            for action in &chain.actions {
                if let Some(argument) = action.args.first() {
                    syn::visit::Visit::visit_expr(flow, argument);
                }
            }
            apply_push_chain(&mut flow.scopes, &chain, &flow.bindings, &flow.locals);
            return;
        }
    }
    syn::visit::visit_expr_method_call(flow, call);
    if flow.in_fn && !flow.dead {
        super::text_mutation::string_mutation(flow, call);
    }
}
