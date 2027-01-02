use super::super::{
    exact_local_callable, is_reassigned_local, resolve, resolve_import, resolve_member, value_proof,
};
use no_mistakes_core::codebase::dependencies::extract::{ShortCircuitOperator, ValueExpression};
use no_mistakes_ts_facts::builtin_receivers::GLOBAL_OBJECTS;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NonSinkProof {
    Proven,
    DepthLimited,
    Unknown,
}

impl NonSinkProof {
    pub(super) fn blocks_inherited_proof(self) -> bool {
        !matches!(self, Self::Unknown)
    }

    fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::Unknown, _) | (_, Self::Unknown) => Self::Unknown,
            (Self::DepthLimited, _) | (_, Self::DepthLimited) => Self::DepthLimited,
            _ => Self::Proven,
        }
    }
}

// Whether this exact value cannot be a configured effect sink. Unknown values
// stay false so a proven parameter can still explain them; platform objects
// and plainly non-callable values must not inherit that proof.
pub(super) fn non_sink_proof(
    ctx: &resolve::ResolveContext<'_>,
    value: &ValueExpression,
    depth: u8,
) -> NonSinkProof {
    if depth >= 4 {
        return NonSinkProof::DepthLimited;
    }
    match value {
        ValueExpression::Null | ValueExpression::Undefined | ValueExpression::Scalar(_) => {
            NonSinkProof::Proven
        }
        ValueExpression::Object(..)
        | ValueExpression::OpenObject(..)
        | ValueExpression::Array(..) => {
            if value_proof::object_is_thenable(value) {
                NonSinkProof::Unknown
            } else {
                NonSinkProof::Proven
            }
        }
        ValueExpression::Member(..) => unshadowed_builtin_member(ctx, value),
        ValueExpression::Named { name, scope, .. } => {
            let Some(scope) = scope else {
                return NonSinkProof::Unknown;
            };
            if exact_local_callable(ctx.ts, name, *scope).is_some()
                || is_reassigned_local(ctx.ts, name, *scope)
            {
                return NonSinkProof::Unknown;
            }
            let flow = &ctx.ts.value_flow;
            let Some(binding) = flow.bindings.iter().find(|binding| {
                binding.scope == *scope
                    && binding.name == *name
                    && binding.immutable
                    && binding.invalidated_at.is_none()
            }) else {
                return NonSinkProof::Unknown;
            };
            if let Some(alternative) = flow
                .callbacks
                .bindings
                .get(scope)
                .and_then(|bindings| bindings.get(name))
            {
                let selected = flow
                    .callbacks
                    .invocation_bindings
                    .get(scope)
                    .and_then(|bindings| bindings.get(name))
                    .unwrap_or(alternative);
                return non_sink_proof(ctx, selected, depth + 1);
            }
            non_sink_proof(ctx, &binding.value, depth + 1)
        }
        ValueExpression::ShortCircuit(ShortCircuitOperator::And, _, right) => {
            non_sink_proof(ctx, right, depth + 1)
        }
        ValueExpression::Default(left, right)
        | ValueExpression::Either(left, right)
        | ValueExpression::Nullish(left, right)
        | ValueExpression::ShortCircuit(_, left, right) => {
            non_sink_proof(ctx, left, depth + 1).and(non_sink_proof(ctx, right, depth + 1))
        }
        _ => NonSinkProof::Unknown,
    }
}

fn unshadowed_builtin_member(
    ctx: &resolve::ResolveContext<'_>,
    value: &ValueExpression,
) -> NonSinkProof {
    let mut root = value;
    while let ValueExpression::Member(base, _) = root {
        root = base;
    }
    let ValueExpression::Named {
        name, scope: None, ..
    } = root
    else {
        return NonSinkProof::Unknown;
    };
    if GLOBAL_OBJECTS.contains(&name.as_str())
        && resolve_import::find_import_binding(ctx.ts, name).is_none()
        && !resolve_member::has_receiver_mutation(ctx.ts, name, None)
    {
        NonSinkProof::Proven
    } else {
        NonSinkProof::Unknown
    }
}
