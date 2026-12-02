fn normalize_input(mut value: Input, syntax: &Syntax, owners: &Owners<'_>) -> Input {
    if let Input::Reference(reference) = value {
        value = local_binding_span(owners, reference)
            .and_then(|binding| syntax.constants.get(&binding))
            .cloned()
            .unwrap_or(Input::Unknown);
    }
    if let Input::Sql { holes, .. } = &mut value {
        for (_, hole) in holes {
            if let Some(key) = hole {
                let reference = syntax.env_references[key];
                if owners.contains_key(&reference) {
                    *hole = None;
                } else {
                    *key = key.rsplit_once('@').unwrap().0.to_string();
                }
            }
        }
    }
    value
}

fn local_binding_span(owners: &Owners<'_>, reference: Span) -> Option<Span> {
    owners
        .get(&reference)
        .filter(|binding| !binding.imported && binding.runtime)
        .map(|binding| (binding.span.start, binding.span.end))
}

pub(super) fn expand_ratchet_constant_aliases(syntax: &mut Syntax, owners: &Owners<'_>) {
    let Some(members) = syntax.ratchet_members.take() else {
        return;
    };
    let aliases = &syntax.ratchet_constant_aliases;
    let mut expanded = Vec::with_capacity(members.len());
    for (call_span, input) in members {
        let Input::Reference(reference) = input else {
            expanded.push((call_span, input));
            continue;
        };
        let mut pending = vec![reference];
        let mut seen = FxHashSet::default();
        while let Some(reference) = pending.pop() {
            let Some(binding) = local_binding_span(owners, reference) else {
                continue;
            };
            if !seen.insert(binding) {
                continue;
            }
            expanded.push((call_span, Input::Reference(reference)));
            if let Some(targets) = aliases.get(&binding) {
                pending.extend(targets.iter().copied().rev());
            }
        }
    }
    syntax.ratchet_members = Some(expanded);
}

pub(super) fn ratchet_members(
    syntax: &mut Syntax,
    owners: &Owners<'_>,
) -> Vec<(Span, u32, String)> {
    let mut out = Vec::new();
    for (span, input) in syntax.ratchet_members.take().into_iter().flatten() {
        if syntax
            .recovery
            .sinks
            .values()
            .any(|sinks| sinks.contains(&span))
        {
            continue;
        }
        let line = crate::codebase::ts_source::byte_offset_to_line(syntax.source, span.0 as usize);
        let mut push_sql = |item: &Input| {
            if let Input::Sql { text, .. } = item {
                if super::super::super::embedded::has_diagnostic_leading_statement(text) {
                    out.push((span, line, text.clone()));
                }
            }
        };
        match &input {
            Input::Reference(reference) => {
                if let Some(binding) = local_binding_span(owners, *reference) {
                    if let Some(item) = syntax.constants.get(&binding) {
                        push_sql(item);
                    }
                    if let Some(items) = syntax.ratchet_constants.get(&binding) {
                        for item in items {
                            push_sql(item);
                        }
                    }
                }
            }
            _ => push_sql(&input),
        }
    }
    out
}
