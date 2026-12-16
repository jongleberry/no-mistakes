use super::resolve::ResolveContext;
use super::resolve_import::find_import_binding;
use super::resolve_member::has_receiver_mutation;
use super::is_reassigned_local;
use crate::codebase::dependencies::extract::{CallableId, ValueExpression};
use crate::codebase::ts_source::facts::TsFileFacts;

pub(super) fn is_native_promise_resolve(ctx: &ResolveContext<'_>, start: u32, end: u32) -> bool {
    let Some(call) = ctx.calls.call_at(ctx.file, ctx.ts, start, "Promise.resolve") else {
        return false;
    };
    let in_function = call.context.is_some_and(|id| {
        ctx.ts
            .callable_scope_ids
            .iter()
            .any(|(cid, scope)| *cid == id && ctx.ts.callable_scopes.contains(scope))
    });
    let eager = call.context.filter(|_| in_function && !call.repeated).and_then(|id| eager_offset(ctx.ts, id, end));
    !ctx.calls
        .promise_overrides
        .is_overridden(ctx.entry, ctx.file, eager.unwrap_or(start), in_function && eager.is_none())
        && call.end == end
        && matches!(&call.callee, ValueExpression::Member(base, method)
            if method == "resolve" && matches!(base.as_ref(),
                ValueExpression::Named { name, scope: None, .. } if name == "Promise"))
        && find_import_binding(ctx.ts, "Promise").is_none()
        && !has_receiver_mutation(ctx.ts, "Promise", None)
}

pub(super) fn exact_local_callable(
    ts: &TsFileFacts,
    name: &str,
    scope: usize,
) -> Option<CallableId> {
    let cb_id = ts
        .callable_bindings
        .iter()
        .find(|(binding_scope, binding_name, _)| *binding_scope == scope && binding_name == name)
        .map(|(_, _, cb_id)| *cb_id)?;
    let is_callable = ts
        .value_flow
        .bindings
        .iter()
        .find(|b| b.scope == scope && b.name == name)
        .is_none_or(|b| matches!(b.value, ValueExpression::Callable(_)));
    is_callable.then_some(cb_id)
}

pub(super) fn is_plain_awaited_binding(ts: &TsFileFacts, name: &str, scope: usize) -> bool {
    exact_local_callable(ts, name, scope).is_some()
        && !is_reassigned_local(ts, name, scope)
        && !has_callable_mutation(ts, name, scope)
}

pub(super) fn object_is_thenable(expr: &ValueExpression) -> bool {
    match expr {
        ValueExpression::Object(props, _) => {
            props.get("__proto__").is_some_and(|v| !matches!(v, ValueExpression::Null))
                || props.get("then").is_some_and(|v| {
                    !matches!(v, ValueExpression::Null | ValueExpression::Undefined | ValueExpression::Scalar(_))
                })
        }
        ValueExpression::OpenObject(..) => true,
        ValueExpression::Array(..) => false,
        _ => true,
    }
}

pub(super) fn has_builtin_mutator_call(ts: &TsFileFacts, name: &str, scope: usize) -> bool {
    ts.value_flow.calls.iter().any(|call| {
        let ValueExpression::Member(base, method) = &call.callee else {
            return false;
        };
        let target_call = matches!(base.as_ref(), ValueExpression::Named { name: obj, scope: None, .. }
            if (obj == "Object" && matches!(method.as_str(), "assign" | "defineProperty" | "defineProperties" | "setPrototypeOf"))
                || (obj == "Reflect" && matches!(method.as_str(), "set" | "defineProperty" | "setPrototypeOf")));
        target_call
            && matches!(
                call.arguments.first(),
                Some(ValueExpression::Named { name: target, scope: Some(target_scope), .. })
                    if target == name && *target_scope == scope
            )
    })
}

pub(super) fn has_callable_mutation(ts: &TsFileFacts, name: &str, scope: usize) -> bool {
    has_receiver_mutation(ts, name, Some(scope))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CallbackValue {
    pub(super) nullish: bool,
    pub(super) falsy_non_nullish: bool,
    pub(super) truthy: bool,
    pub(super) thenable: bool,
    pub(super) preserved_callable: bool,
}

impl CallbackValue {
    pub(super) const NULLISH: Self = Self {
        nullish: true,
        falsy_non_nullish: false,
        truthy: false,
        thenable: false,
        preserved_callable: false,
    };
    pub(super) const FRESH_FUNCTION: Self = Self {
        nullish: false,
        falsy_non_nullish: false,
        truthy: true,
        thenable: false,
        preserved_callable: true,
    };
    pub(super) const OBJECT: Self = Self {
        thenable: true,
        preserved_callable: false,
        ..Self::FRESH_FUNCTION
    };
    pub(super) const NON_THENABLE_OBJECT: Self = Self {
        thenable: false,
        preserved_callable: false,
        ..Self::FRESH_FUNCTION
    };
    pub(super) const UNKNOWN: Self = Self {
        nullish: true,
        falsy_non_nullish: true,
        truthy: true,
        thenable: true,
        preserved_callable: false,
    };

    pub(super) fn from_known_callable(known: bool) -> Self {
        if known {
            Self::OBJECT
        } else {
            Self::UNKNOWN
        }
    }

    pub(super) fn scalar(truthy: bool) -> Self {
        Self {
            truthy,
            falsy_non_nullish: !truthy,
            preserved_callable: false,
            ..Self::FRESH_FUNCTION
        }
    }

    pub(super) fn union(self, other: Self) -> Self {
        Self {
            nullish: self.nullish || other.nullish,
            falsy_non_nullish: self.falsy_non_nullish || other.falsy_non_nullish,
            truthy: self.truthy || other.truthy,
            thenable: self.thenable || other.thenable,
            preserved_callable: self.preserved_callable || other.preserved_callable,
        }
    }

    pub(super) fn non_nullish(self) -> Self {
        Self {
            nullish: false,
            ..self
        }
    }

    pub(super) fn only_truthy(self) -> Self {
        Self {
            nullish: false,
            falsy_non_nullish: false,
            ..self
        }
    }

    pub(super) fn only_falsy(self) -> Self {
        Self {
            truthy: false,
            thenable: false,
            preserved_callable: false,
            ..self
        }
    }

    pub(super) fn awaited(self) -> Self {
        if self.thenable {
            Self {
                preserved_callable: self.preserved_callable,
                ..Self::UNKNOWN
            }
        } else {
            self
        }
    }
}

#[cfg(test)]
#[path = "value_proof_tests.rs"]
mod tests;

include!("promise_eager.rs");
