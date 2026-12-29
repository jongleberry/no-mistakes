use super::classification::IdentifierUse;
use super::{
    binding_tag, classify_value, is_finite_validator, unique_closed_collection, BTreeSet, Bindings,
    Facts, Graph, Path, Provenance, RegistryKind, ValueCall, ValueExpression,
};

pub(super) fn with_context(
    graph: &dyn Graph,
    facts: &dyn Facts,
    file: &Path,
    value_call: &ValueCall,
    out: &mut BTreeSet<Provenance>,
    bindings: &Bindings<'_>,
    usage: IdentifierUse<'_>,
) {
    if binding_tag::is_bind_tag(bindings, file, value_call)
        || (usage.members().is_empty()
            && bindings.identifier_return(
                file,
                value_call,
                matches!(
                    usage,
                    IdentifierUse::Identifier | IdentifierUse::AwaitedIdentifier
                ),
            ))
        || is_finite_validator(graph, facts, &bindings.routes, file, &value_call.callee)
        || closed_map_lookup(facts, file, value_call)
    {
        return;
    }
    if bindings.identifier_returns.is_some()
        && matches!(
            usage,
            IdentifierUse::Identifier | IdentifierUse::AwaitedIdentifier
        )
        && matches!(value_call.callee, ValueExpression::Named { .. })
        && !facts.get_ts_facts(file).is_some_and(|ts| {
            ts.value_flow
                .tagged_templates
                .contains_key(&(value_call.offset, value_call.end))
        })
    {
        let forwarded = super::super::validators::forwarded_argument(
            graph,
            facts,
            &bindings.routes,
            file,
            &value_call.callee,
            matches!(usage, IdentifierUse::AwaitedIdentifier),
        )
        .filter(|index| value_call.spread_at.is_none_or(|spread| spread > *index))
        .and_then(|index| value_call.arguments.get(index));
        if let Some(argument) = forwarded {
            match forwarder_guard(graph, facts, file, value_call, bindings) {
                Some(true) => {}
                Some(false) => super::classify(graph, facts, file, argument, out, bindings),
                None => {
                    out.insert(Provenance::UnresolvedHelper);
                }
            }
        } else {
            out.insert(Provenance::UnresolvedHelper);
        }
        return;
    }
    classify_value(graph, facts, file, &value_call.callee, out, bindings);
    for argument in value_call.arguments.iter() {
        classify_value(graph, facts, file, argument, out, bindings);
    }
}

fn closed_map_lookup(facts: &dyn Facts, file: &Path, value_call: &ValueCall) -> bool {
    let ValueExpression::Member(inner, method) = &value_call.callee else {
        return false;
    };
    if method != "get" {
        return false;
    }
    let ValueExpression::Named { name, .. } = inner.as_ref() else {
        return false;
    };
    facts
        .get_ts_facts(file)
        .is_some_and(|ts| unique_closed_collection(ts.value_flow, name, RegistryKind::Map))
}

// All return paths must validate the forwarded argument. A mixed proof
// cannot show whether this invocation reaches an unchecked return.
fn forwarder_guard(
    graph: &dyn Graph,
    facts: &dyn Facts,
    file: &Path,
    call: &ValueCall,
    bindings: &Bindings<'_>,
) -> Option<bool> {
    let (producer, id) = graph.unique_call(file, call.offset)?;
    let flow = facts.get_ts_facts(producer)?.value_flow;
    let mut proofs = flow
        .returns
        .iter()
        .filter(|(owner, _)| owner == id)
        .map(|(_, value)| bindings.helper_proven(producer, value));
    let first = proofs.next()?;
    proofs.all(|proof| proof == first).then_some(first)
}
