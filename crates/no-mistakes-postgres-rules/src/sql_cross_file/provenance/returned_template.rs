use super::{
    classify, identifier_positions::parsed_identifier_positions, value_call_at, Bindings, Graph,
    Provenance, SqlCall, ValueExpression,
};
use no_mistakes_ts_facts::extract::{CallableId, ValueCall, ValueFlowFacts};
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
        let Some((return_index, (_, ValueExpression::Derived(holes)))) = returns.next() else {
            return out;
        };
        let Some(parts) = flow.identifiers.template_returns.get(&return_index) else {
            return out;
        };
        if returns.next().is_some() {
            return out;
        }
        let Some(positions) = positions(parts).filter(|_| parts.len() == holes.len() + 1) else {
            return BTreeSet::from([Provenance::UnresolvedHelper]);
        };
        for (index, hole) in holes.iter().enumerate() {
            if !positions.contains(&(index as u32 + 1)) {
                continue;
            }
            if flow
                .identifiers
                .compound_parameter_holes
                .contains(&(return_index, index))
            {
                out.insert(Provenance::UnresolvedHelper);
            } else if let Some(source) = source(flow, *id, helper, hole) {
                // A locally bound process object is not Node's environment.
                if !shadowed_process(source) {
                    classify(graph, self.facts, file, source, &mut out, self);
                }
            } else {
                out.insert(Provenance::UnresolvedHelper);
            }
        }
        out
    }
}

// A formal is not itself an unbounded source. Only substitute a direct,
// unchanged parameter with its actual argument at this invocation.
fn source<'a>(
    flow: &ValueFlowFacts,
    owner: CallableId,
    helper: &'a ValueCall,
    hole: &'a ValueExpression,
) -> Option<&'a ValueExpression> {
    let root = member_root(hole);
    let ValueExpression::Named {
        name,
        scope: Some(scope),
        ..
    } = root
    else {
        return Some(hole);
    };
    let Some(param) = flow
        .parameters
        .iter()
        .find(|param| param.owner == owner && param.scope == *scope && param.name == *name)
    else {
        return Some(hole);
    };
    if !matches!(hole, ValueExpression::Named { .. })
        || param.has_default
        || !param.projection.is_empty()
        || param.invalidated_at.is_some()
        || !param.mutation_contexts.is_empty()
    {
        return None;
    }
    helper.arguments.get(param.index)
}

fn member_root(source: &ValueExpression) -> &ValueExpression {
    let mut root = source;
    while let ValueExpression::Member(inner, _) = root {
        root = inner;
    }
    root
}

fn shadowed_process(source: &ValueExpression) -> bool {
    matches!(member_root(source), ValueExpression::Named { name, scope: Some(_), .. } if name == "process")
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
