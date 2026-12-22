//! In-place mutation of tracked SQL text: appending known text or going opaque.
use super::scope::{self, Handle};
use super::Flow;
use syn::Expr;

/// In-place string changes on a tracked text either append known text
/// (`push_str`) or make the value opaque, mirroring `compound_assign`.
pub(super) fn string_mutation(flow: &mut Flow, call: &syn::ExprMethodCall) {
    if flow.probing {
        return;
    }
    mutate_string(
        &mut flow.scopes,
        &flow.bindings,
        &flow.locals,
        call,
    );
}

/// The scope-level half of `string_mutation`, shared with the helper prelude
/// evaluator: true when the call is a mutating string method on a tracked
/// text, after writing the append or the opaque value through to its frame.
pub(super) fn mutate_string(
    scopes: &mut [std::collections::BTreeMap<String, Handle>],
    bindings: &crate::prepared::rust_sql::bindings::Bindings,
    locals: &[crate::prepared::rust_sql::bindings::Bindings],
    call: &syn::ExprMethodCall,
) -> bool {
    let method = call.method.to_string();
    let append = method == "push_str" && call.args.len() == 1;
    if !append
        && !matches!(
            method.as_str(),
            "push" | "insert_str" | "insert" | "clear" | "truncate" | "replace_range"
        )
    {
        return false;
    }
    let super::place::Place::Name(name) = super::place::peel_place(&call.receiver) else {
        return false;
    };
    let name = name.to_string();
    let Some(Handle::Text { id, text }) = scope::lookup(scopes, &name) else {
        return false;
    };
    if append {
        let mut text = text;
        let argument = call.args.first().expect("push_str has one argument");
        text.append(super::text::expression(scopes, argument, bindings, locals));
        scope::replace(scopes, &name, Handle::Text { id, text });
    } else {
        scope::replace(
            scopes,
            &name,
            Handle::Value {
                id: super::origin::byte_start(call),
            },
        );
    }
    true
}

/// A mutable borrow of a tracked text can change it out of sight, so the text
/// goes opaque rather than rules checking a stale prefix.
pub(super) fn mutable_borrow(flow: &mut Flow, expr: &Expr) {
    if flow.probing {
        return;
    }
    match super::place::peel_place(expr) {
        super::place::Place::Name(name) => {
            let name = name.to_string();
            if matches!(
                scope::lookup(&flow.scopes, &name),
                Some(Handle::Text { .. })
            ) {
                scope::replace(
                    &mut flow.scopes,
                    &name,
                    Handle::Value {
                        id: super::origin::byte_start(expr),
                    },
                );
            }
        }
        super::place::Place::Reborrow(inner) => mutable_borrow(flow, inner),
        super::place::Place::Other => {}
    }
}

/// `write!`/`writeln!` borrow their first argument mutably.
pub(super) fn write_borrow(flow: &mut Flow, expr: &syn::ExprMacro) {
    if flow.probing {
        return;
    }
    let write =
        expr.mac.path.segments.last().is_some_and(|segment| {
            matches!(segment.ident.to_string().as_str(), "write" | "writeln")
        });
    if !write {
        return;
    }
    use syn::parse::Parser as _;
    let parsed = syn::punctuated::Punctuated::<Expr, syn::Token![,]>::parse_terminated
        .parse2(expr.mac.tokens.clone());
    if let Ok(args) = parsed {
        if let Some(first) = args.first() {
            mutable_borrow(flow, first);
        }
    }
}
