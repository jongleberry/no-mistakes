//! Overload selection: a call credits the same-named functions its labels and literals can reach.
use super::resolve_lookup::{DeclKey, LookupIndex};
use no_mistakes_core::codebase::swift::exports::{SwiftCall, SwiftLiteral, SwiftParam};

impl LookupIndex {
    /// Drop function overloads the call cannot select. Non-functions and unresolvable
    /// argument types stay candidates, so only a provable mismatch removes an overload.
    pub(super) fn select(&self, keys: Vec<DeclKey>, call: &SwiftCall) -> Vec<DeclKey> {
        keys.into_iter()
            .filter(|key| {
                let params = self
                    .decls
                    .get(key)
                    .and_then(|(_, decl)| decl.params.as_deref());
                params.is_none_or(|params| accepts(params, call))
            })
            .collect()
    }
}

fn accepts(params: &[SwiftParam], call: &SwiftCall) -> bool {
    let mut next = 0;
    // A variadic parameter that just matched also takes the unlabeled arguments that follow it.
    let mut open: Option<&SwiftParam> = None;
    for arg in &call.args {
        if open.is_some_and(|v| arg.label.is_none() && fits(arg.literal, &v.ty)) {
            continue;
        }
        loop {
            let Some(param) = params.get(next) else {
                return false;
            };
            if param.label == arg.label && fits(arg.literal, &param.ty) {
                open = param.variadic.then_some(param);
                next += usize::from(!param.variadic);
                break;
            }
            if !(param.has_default || param.variadic) {
                return false;
            }
            next += 1;
        }
    }
    call.trailing_closure || params[next..].iter().all(|p| p.has_default || p.variadic)
}

enum Builtin {
    Str,
    Int,
    Float,
    Bool,
}

fn builtin(ty: &str) -> Option<Builtin> {
    match ty.trim().trim_end_matches(['?', '!']) {
        "String" | "Substring" | "Character" | "StaticString" => Some(Builtin::Str),
        "Int" | "Int8" | "Int16" | "Int32" | "Int64" | "UInt" | "UInt8" | "UInt16" | "UInt32"
        | "UInt64" => Some(Builtin::Int),
        "Double" | "Float" | "Float16" | "Float80" | "CGFloat" => Some(Builtin::Float),
        "Bool" => Some(Builtin::Bool),
        _ => None,
    }
}

/// A literal only rules out a parameter type when both are standard-library scalars.
fn fits(literal: Option<SwiftLiteral>, ty: &str) -> bool {
    matches!(
        (literal, builtin(ty)),
        (None, _)
            | (_, None)
            | (Some(SwiftLiteral::Str), Some(Builtin::Str))
            | (Some(SwiftLiteral::Int), Some(Builtin::Int | Builtin::Float))
            | (Some(SwiftLiteral::Double), Some(Builtin::Float))
            | (Some(SwiftLiteral::Bool), Some(Builtin::Bool))
    )
}

#[cfg(test)]
#[path = "resolve_select_tests.rs"]
mod tests;
