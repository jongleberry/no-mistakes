use super::{
    classify, identifier_positions::parsed_identifier_positions, value_call_at, Bindings, Graph,
    Provenance, SqlCall, ValueExpression,
};
use no_mistakes_ts_facts::extract::{TextOrigin, ValueCall, ValueFlowFacts};
use std::collections::BTreeSet;
use std::fmt::Write;

impl Bindings<'_> {
    /// Only the unbounded identifier rule requests whole-statement provenance.
    /// Keep the synthetic text out of the shared executable SQL and registry checks.
    pub fn returned_identifier_sources(
        &self,
        graph: &dyn Graph,
        call: &SqlCall<'_>,
        start: u32,
        end: u32,
    ) -> BTreeSet<Provenance> {
        let mut out = BTreeSet::new();
        let Some(helper) = value_call_at(self.facts, &call.file, start, end) else {
            return out;
        };
        let ValueExpression::Named {
            name,
            scope,
            offset,
            ..
        } = &helper.callee
        else {
            return out;
        };
        let Some((file, id)) = graph.unique_call(&call.file, *offset) else {
            return out;
        };
        let Some(ts) = self.facts.get_ts_facts(file) else {
            return out;
        };
        let flow = ts.value_flow;
        if file != call.file
            || helper.bound
            || helper.spread_at.is_some()
            || ts.parse_error.is_some()
            || ts.operational_error.is_some()
            || flow.incomplete_reason.is_some()
            || flow.async_callables.contains(id)
            || flow.generator_callables.contains(id)
            || flow.identifier_writes.iter().any(|write| {
                write.scope == scope.unwrap_or(0) && write.name == *name && write.members.is_empty()
            })
        {
            return out;
        }
        // Fallthrough also contributes a return. Never pick one branch of a choice.
        let mut returns = flow
            .returns
            .iter()
            .enumerate()
            .filter(|(_, (owner, _))| owner == id);
        let Some((return_index, (_, value))) = returns.next() else {
            return out;
        };
        if returns.next().is_some() {
            return out;
        }
        let identifiers = &flow.identifiers;
        // Unknown represents a scalar literal unless extraction recorded an
        // opaque expression or a computed registry read for this return.
        if matches!(value, ValueExpression::Unknown)
            && !identifiers.opaque_identifier_returns.contains(id)
            && !identifiers.record_returns.contains_key(&return_index)
        {
            return out;
        }
        let (ValueExpression::Derived(holes), Some(parts)) =
            (value, identifiers.template_returns.get(&return_index))
        else {
            return BTreeSet::from([Provenance::UnresolvedHelper]);
        };
        let Some(positions) = positions(parts).filter(|_| parts.len() == holes.len() + 1) else {
            return BTreeSet::from([Provenance::UnresolvedHelper]);
        };
        for (index, hole) in holes.iter().enumerate() {
            if !positions.contains(&(index as u32 + 1)) {
                continue;
            }
            let origin = flow
                .identifiers
                .template_origins
                .get(&return_index)
                .and_then(|origin| part(Some(origin), index));
            if origin.is_some_and(|origin| origin.literal) || self.helper_proven(file, hole) {
                continue;
            }
            let input = identifiers.parameter_holes.get(&(return_index, index));
            let Some((source, origin)) = source(flow, helper, hole, input, origin) else {
                out.insert(Provenance::UnresolvedHelper);
                continue;
            };
            match super::env::helper_process(self, file, source) {
                Some(false) => {}
                Some(true) if !opaque(source, origin) => {
                    classify(graph, self.facts, file, source, &mut out, self);
                }
                _ => {
                    out.insert(Provenance::UnresolvedHelper);
                }
            }
        }
        out
    }
}

// A formal is not itself an unbounded source. Only substitute an unchanged
// parameter or a chain of const aliases with its actual argument at this invocation.
fn source<'a>(
    flow: &'a ValueFlowFacts,
    helper: &'a ValueCall,
    hole: &'a ValueExpression,
    input: Option<&Option<usize>>,
    origin: Option<&'a TextOrigin>,
) -> Option<(&'a ValueExpression, Option<&'a TextOrigin>)> {
    let Some(input) = input else {
        return Some((hole, origin));
    };
    let param = flow.parameters.get((*input)?)?;
    if param.has_default
        || !param.projection.is_empty()
        || param.invalidated_at.is_some()
        || !param.mutation_contexts.is_empty()
    {
        return None;
    }
    let origin = flow
        .identifiers
        .helper_arguments
        .as_ref()
        .and_then(|origins| origins.argument((helper.offset, helper.end), param.index));
    Some((helper.arguments.get(param.index)?, origin))
}

fn part(origin: Option<&TextOrigin>, index: usize) -> Option<&TextOrigin> {
    origin?.parts.get(index)?.as_ref()
}

// Lowering uses Unknown for both scalar literals and unsupported expressions.
fn opaque(value: &ValueExpression, origin: Option<&TextOrigin>) -> bool {
    match value {
        ValueExpression::Unknown => !origin.is_some_and(|origin| origin.literal),
        ValueExpression::Derived(values) => values
            .iter()
            .enumerate()
            .any(|(index, value)| opaque(value, part(origin, index))),
        ValueExpression::Member(inner, _) | ValueExpression::Awaited(inner) => {
            opaque(inner, origin)
        }
        ValueExpression::Nullish(left, right)
        | ValueExpression::Either(left, right)
        | ValueExpression::Default(left, right)
        | ValueExpression::ShortCircuit(_, left, right) => {
            opaque(left, part(origin, 0)) || opaque(right, part(origin, 1))
        }
        _ => false,
    }
}

fn positions(parts: &[String]) -> Option<BTreeSet<u32>> {
    let mut sql = String::new();
    for (index, part) in parts.iter().enumerate() {
        if part.to_ascii_lowercase().contains("sql_placeholder_") {
            return None;
        }
        if index > 0 {
            let _ = write!(sql, "sql_placeholder_{index}");
        }
        sql.push_str(part);
    }
    parsed_identifier_positions(&sql)
}
