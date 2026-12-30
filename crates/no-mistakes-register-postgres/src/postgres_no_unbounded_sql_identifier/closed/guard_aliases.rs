use super::{
    binding_proven, bounded, guard_applies, guard_subject_holds, written_since, Bindings,
    CheckFactMap, CompiledOptions, DepGraph, GuardKind, SqlCall, ValueExpression, ValueFlowFacts,
};
use no_mistakes_core::codebase::dependencies::extract::{CallableId, TextOrigin};
use no_mistakes_core::codebase::dependencies::graph::TsFactLookup;
use no_mistakes_core::fx::FxHashSet;

pub(super) fn proven(
    graph: &DepGraph,
    opts: &CompiledOptions,
    facts: &CheckFactMap,
    bindings: &Bindings<'_>,
    call: &SqlCall<'_>,
    flow: &ValueFlowFacts,
    reference: (&str, usize, u32, &[String]),
) -> bool {
    let Some(context) = flow.calls.iter().find_map(|value_call| {
        ((value_call.offset, value_call.end) == call.span).then_some(value_call.context)
    }) else {
        return false;
    };
    Proof {
        graph,
        opts,
        facts,
        bindings,
        file: &call.file,
        flow,
        allow_closed_types: false,
    }
    .reference(reference, context, &mut FxHashSet::default())
}

pub(in super::super) fn hole_proven(
    graph: &DepGraph,
    opts: &CompiledOptions,
    facts: &CheckFactMap,
    bindings: &Bindings<'_>,
    file: &std::path::Path,
    flow: &ValueFlowFacts,
    value: (&ValueExpression, Option<&TextOrigin>),
) -> bool {
    Proof {
        graph,
        opts,
        facts,
        bindings,
        file,
        flow,
        allow_closed_types: false,
    }
    .expression(value.0, value.1, &mut FxHashSet::default())
}

pub(in super::super) fn helper_proof<'a>(
    graph: &'a DepGraph,
    opts: &'a CompiledOptions,
    facts: &'a CheckFactMap,
) -> impl Fn(&Bindings<'_>, &std::path::Path, &ValueExpression) -> bool + 'a {
    move |bindings, file, value| {
        let Some(ts) = facts.get_ts_facts(file) else {
            return false;
        };
        hole_proven(
            graph,
            opts,
            facts,
            bindings,
            file,
            &ts.value_flow,
            (value, None),
        )
    }
}

mod values;

#[derive(Clone, Copy)]
struct Proof<'a, 'b> {
    graph: &'a DepGraph,
    opts: &'a CompiledOptions,
    facts: &'a CheckFactMap,
    bindings: &'a Bindings<'b>,
    file: &'a std::path::Path,
    flow: &'a ValueFlowFacts,
    allow_closed_types: bool,
}

impl Proof<'_, '_> {
    fn reference(
        &self,
        reference: (&str, usize, u32, &[String]),
        context: Option<CallableId>,
        seen: &mut FxHashSet<(usize, String, u32)>,
    ) -> bool {
        let (name, scope, offset, members) = reference;
        if members.is_empty()
            && self
                .flow
                .identifiers
                .each_parameters
                .get(&scope)
                .is_some_and(|names| names.contains(name))
        {
            return true;
        }
        if self.has_guard(reference, context) {
            return true;
        }
        if self
            .bindings
            .widened_finite_string(self.file, scope, name, offset)
        {
            return false;
        }
        if self.allow_closed_types
            && (self.bindings.closed_member(self.file, scope, name, members)
                || (members.is_empty() && self.bindings.closed_parameter(self.file, scope, name)))
        {
            return true;
        }
        if members.is_empty() {
            if let Some(proven) = self.written_local(name, scope, offset, seen) {
                return proven;
            }
        }
        let Some(binding) = self.bindings.value(self.file, scope, name, offset) else {
            return false;
        };
        if binding_proven(
            self.graph,
            self.facts,
            self.bindings,
            self.file,
            self.flow,
            binding,
            members,
        ) {
            return true;
        }
        let key = (binding.scope, binding.name.clone(), binding.declared_at);
        let keeps = self.bindings.keeps_value(self.file, binding);
        if !keeps || !seen.insert(key.clone()) {
            return false;
        }
        let origin = self
            .flow
            .identifier_text_origins
            .as_ref()
            .and_then(|origins| origins.binding(binding.scope, &binding.name, binding.declared_at));
        let proven = self.member_expression(&binding.value, members, origin, seen);
        seen.remove(&key);
        proven
    }

    fn expression(
        &self,
        value: &ValueExpression,
        origin: Option<&TextOrigin>,
        seen: &mut FxHashSet<(usize, String, u32)>,
    ) -> bool {
        if origin.is_some_and(|origin| origin.literal) {
            return true;
        }
        match value {
            ValueExpression::Named {
                name,
                scope,
                offset,
                context,
            } => self.reference((name, scope.unwrap_or(0), *offset, &[]), *context, seen),
            ValueExpression::Derived(parts) => {
                !parts.is_empty() && self.every(parts.iter(), origin, seen)
            }
            // `a ?? b`, `a || b`, a ternary and a default hold either side.
            ValueExpression::Nullish(left, right)
            | ValueExpression::Either(left, right)
            | ValueExpression::Default(left, right) => {
                self.every([left.as_ref(), right.as_ref()].into_iter(), origin, seen)
            }
            ValueExpression::Member(base, key) => {
                self.member_expression(base, std::slice::from_ref(key), None, seen)
            }
            ValueExpression::Call(_, _) | ValueExpression::Awaited(_) => {
                self.bindings.identifier_value(self.file, value, &[])
            }
            ValueExpression::Undefined | ValueExpression::Null | ValueExpression::Scalar(_) => true,
            _ => false,
        }
    }
}

#[cfg(test)]
#[path = "guard_aliases_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "composition_tests.rs"]
mod composition_tests;
