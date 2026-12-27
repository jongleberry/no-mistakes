use super::{
    env_from_chain, env_key, named_provenance, text_tag, value_call_at, BTreeSet, Bindings, Facts,
    Graph, Path, Provenance, ValueExpression,
};

#[derive(Clone, Copy)]
pub(super) enum IdentifierUse<'a> {
    Identifier,
    AwaitedIdentifier,
    Value,
    Member(&'a [String]),
}

impl<'a> IdentifierUse<'a> {
    pub(super) fn members(self) -> &'a [String] {
        match self {
            Self::Member(members) => members,
            _ => &[],
        }
    }
}

pub(super) fn classify(
    graph: &dyn Graph,
    facts: &dyn Facts,
    file: &Path,
    expr: &ValueExpression,
    out: &mut BTreeSet<Provenance>,
    bindings: &Bindings<'_>,
) {
    classify_in(
        graph,
        facts,
        file,
        expr,
        out,
        bindings,
        IdentifierUse::Identifier,
    );
}

pub(super) fn classify_value(
    graph: &dyn Graph,
    facts: &dyn Facts,
    file: &Path,
    expr: &ValueExpression,
    out: &mut BTreeSet<Provenance>,
    bindings: &Bindings<'_>,
) {
    classify_in(
        graph,
        facts,
        file,
        expr,
        out,
        bindings,
        IdentifierUse::Value,
    );
}

pub(super) fn classify_in(
    graph: &dyn Graph,
    facts: &dyn Facts,
    file: &Path,
    expr: &ValueExpression,
    out: &mut BTreeSet<Provenance>,
    bindings: &Bindings<'_>,
    usage: IdentifierUse<'_>,
) {
    if matches!(usage, IdentifierUse::Value) && bindings.identifier_value_without_usage(file, expr)
    {
        return;
    }
    if super::super::metadata_row_projection(graph, facts, bindings, file, expr, usage.members()) {
        return;
    }
    let env = if usage.members().is_empty() {
        env_key(facts, file, expr).map(str::to_owned).or_else(|| {
            matches!(expr, ValueExpression::Member(_, _))
                .then(|| bindings.env(file, expr, &[]))
                .flatten()
        })
    } else {
        env_from_chain(facts, file, expr, usage.members())
    };
    if let Some(key) = env {
        out.insert(Provenance::ProcessEnv(key));
        return;
    }
    match expr {
        ValueExpression::Derived(parts) => {
            let usage = if matches!(usage, IdentifierUse::Member(_)) {
                IdentifierUse::Value
            } else {
                usage
            };
            for part in parts.iter() {
                classify_in(graph, facts, file, part, out, bindings, usage);
            }
        }
        ValueExpression::Call(start, end) => {
            if let Some(value_call) = value_call_at(facts, file, *start, *end) {
                super::classification_calls::with_context(
                    graph, facts, file, value_call, out, bindings, usage,
                );
            }
        }
        ValueExpression::Awaited(inner) => {
            if let ValueExpression::Call(start, end) = inner.as_ref() {
                if value_call_at(facts, file, *start, *end).is_some_and(|call| {
                    super::super::validators::awaited_finite(
                        graph,
                        facts,
                        &bindings.routes,
                        file,
                        &call.callee,
                    )
                }) {
                    return;
                }
            }
            let usage = match (usage, inner.as_ref()) {
                (IdentifierUse::Identifier, ValueExpression::Call(..)) => {
                    IdentifierUse::AwaitedIdentifier
                }
                _ => usage,
            };
            classify_in(graph, facts, file, inner, out, bindings, usage);
        }
        ValueExpression::Member(inner, key) => {
            if usage.members().is_empty()
                && text_tag::projection_span(bindings, file, expr).is_some()
            {
                return;
            }
            let mut members = vec![key.clone()];
            let mut current = inner.as_ref();
            while let ValueExpression::Member(next, next_key) = current {
                members.push(next_key.clone());
                current = next.as_ref();
            }
            members.reverse();
            members.extend_from_slice(usage.members());
            classify_in(
                graph,
                facts,
                file,
                current,
                out,
                bindings,
                IdentifierUse::Member(&members),
            );
        }
        ValueExpression::Nullish(left, right)
        | ValueExpression::Default(left, right)
        | ValueExpression::Either(left, right)
        | ValueExpression::ShortCircuit(_, left, right) => {
            classify_in(graph, facts, file, left, out, bindings, usage);
            classify_in(graph, facts, file, right, out, bindings, usage);
        }
        ValueExpression::Object(fields, _) | ValueExpression::Array(fields) => {
            for value in fields.values() {
                classify_in(
                    graph,
                    facts,
                    file,
                    value,
                    out,
                    bindings,
                    IdentifierUse::Value,
                );
            }
        }
        ValueExpression::Named {
            name,
            scope,
            offset,
            ..
        } => {
            out.insert(named_provenance(
                facts,
                file,
                name,
                *scope,
                *offset,
                usage.members(),
            ));
        }
        _ => {}
    }
}
