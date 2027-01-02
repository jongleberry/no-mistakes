use super::{GraphEdgeBuildInputs, TsFactLookup, CallableResolutionIndexes, ResolvedCallSite, FlowValue, ResolvedCallTarget, graph_call_target_node, KnownCallTargetRef, KnownCallTarget, ResolvedCallCandidate, ResolvedCallAlternatives};

pub(super) fn apply_value(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    indexes: &CallableResolutionIndexes,
    site: &mut ResolvedCallSite,
    value: FlowValue,
    replacement_read: bool,
) {
    let mut value = value;
    loop {
        value = match value {
            FlowValue::Possible(inner) => {
                apply_value(inputs, facts, indexes, site, *inner, replacement_read);
                possible::widen(&inputs.interner, site);
                return;
            }
            FlowValue::Provenance {
                executor,
                typed,
                members,
                ..
            } => {
                if !typed.is_empty() || !members.is_empty() {
                    let extras = site.extras_mut();
                    extras.typed_from.extend(typed.into_iter().map(|(a, b)| {
                        (inputs.interner.intern_str(a), inputs.interner.intern_str(b))
                    }));
                    extras.returned_member_from.extend(members.into_iter().map(|(a, b, c)| {
                        (
                            inputs.interner.intern_str(a),
                            inputs.interner.intern_str(b),
                            inputs.interner.intern_str(c),
                        )
                    }));
                }
                *executor
            }
            FlowValue::Returned {
                factory, executor, ..
            } => {
                if !factory.is_empty() {
                    site.extras_mut().returned_from.extend(factory.into_iter().map(|(a, b)| {
                        (inputs.interner.intern_str(a), inputs.interner.intern_str(b))
                    }));
                }
                *executor
            }
            FlowValue::Bound { target, .. }
            | FlowValue::TypedObject {
                executor: target, ..
            } => *target,
            FlowValue::Choice(values) => {
                site.target = ResolvedCallTarget::Unknown;
                site.target_node = None;
                let alternatives: Vec<_> = values
                    .into_iter()
                    .map(|value| {
                        let mut alternative = site.clone();
                        alternative.clear_alternatives();
                        apply_value(
                            inputs,
                            facts,
                            indexes,
                            &mut alternative,
                            value,
                            replacement_read,
                        );
                        alternative
                    })
                    .collect();
                site.target = super::choice_targets::target(&inputs.interner, &alternatives);
                site.set_alternatives(alternatives);
                return;
            }
            other => {
                value = other;
                break;
            }
        };
    }
    if matches!(
        value,
        FlowValue::Promise(_)
            | FlowValue::Uncallable
            | FlowValue::Object { .. }
            | FlowValue::Array { .. }
            | FlowValue::Undefined
            | FlowValue::Null
    ) {
        site.clear_provenance();
    }
    if indexes.external_namespaces
        && matches!(&value, FlowValue::Target(ResolvedCallTarget::ModuleExport { export_path, .. }) if export_path.is_empty())
    {
        value = FlowValue::Uncallable;
    }
    if matches!(value, FlowValue::Promise(_) | FlowValue::Uncallable) {
        site.target = ResolvedCallTarget::Unknown;
        site.target_node = None;
        return;
    }
    if replacement_read
        || matches!(
            value,
            FlowValue::Target(ResolvedCallTarget::Alternatives(_))
        )
    {
        // A replacement read owns Unknown too; never retain its stale initial edge.
        site.target = match value {
            FlowValue::Target(target) => target,
            _ => ResolvedCallTarget::Unknown,
        };
        site.target_node = None;
        return;
    }
    let (target, exact_id) = match value {
        FlowValue::Callable { file, scope, id } => {
            let file = inputs.interner.intern_path(file);
            let scope = inputs.interner.intern_str(scope);
            let target = match &site.target {
                ResolvedCallTarget::ModuleExport {
                    specifier,
                    export_path,
                    ..
                } => ResolvedCallTarget::ModuleExport {
                    specifier: std::sync::Arc::clone(specifier),
                    export_path: std::sync::Arc::clone(export_path),
                    repository_target: Some(Box::new((file, scope))),
                    callable_id: Some(id),
                },
                _ => ResolvedCallTarget::RepositoryFunction { file, scope },
            };
            (target, Some(id))
        }
        FlowValue::Target(target)
            if matches!(site.target, ResolvedCallTarget::Unknown)
                || matches!(
                    target,
                    ResolvedCallTarget::ModuleExport {
                        repository_target: Some(_),
                        ..
                    }
                ) =>
        {
            (target, None)
        }
        _ => return,
    };
    if let Some(node) = graph_call_target_node(&inputs.interner, facts, indexes, &target, exact_id)
    {
        site.target_node = Some(Box::new(node));
    }
    site.target = target;
}

#[path = "possible_targets.rs"]
mod possible;
