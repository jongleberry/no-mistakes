fn normalize_input(mut value: Input, syntax: &Syntax, owners: &Owners<'_>, ratchet: bool) -> Input {
    if let Input::Reference(reference) = value {
        value = local_binding_span(owners, reference)
            .and_then(|binding| {
                syntax.constants.get(&binding).or_else(|| {
                    ratchet.then(|| syntax.ratchet_tagged_constants.get(&binding)).flatten()
                })
            })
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
    let Some(members) = &mut syntax.ratchet_members else {
        return;
    };
    let aliases = &syntax.ratchet_constant_aliases;
    let mut resolved = FxHashMap::default();
    for (_, input) in members {
        if let Input::Reference(reference) = input {
            *input = follow_aliases(*reference, owners, aliases, &mut resolved)
                .map_or(Input::Unknown, Input::Reference);
        }
    }
}

fn follow_aliases(
    mut reference: Span,
    owners: &Owners<'_>,
    aliases: &FxHashMap<Span, Span>,
    resolved: &mut FxHashMap<Span, Option<Span>>,
) -> Option<Span> {
    use std::collections::hash_map::Entry;

    let mut path = Vec::new();
    let terminal = loop {
        let Some(binding) = local_binding_span(owners, reference) else {
            break None;
        };
        let Some(&next) = aliases.get(&binding) else {
            break Some(reference);
        };
        match resolved.entry(binding) {
            Entry::Occupied(entry) => break *entry.get(),
            Entry::Vacant(entry) => entry.insert(None),
        };
        path.push(binding);
        reference = next;
    };
    for binding in path {
        resolved.insert(binding, terminal);
    }
    terminal
}

pub(super) fn ratchet_members(
    syntax: &mut Syntax,
    owners: &Owners<'_>,
) -> Vec<(Span, u32, String)> {
    syntax
        .ratchet_members
        .take()
        .into_iter()
        .flatten()
        .filter(|(span, _)| !syntax.recovery.sinks.values().any(|sinks| sinks.contains(span)))
        .filter_map(|(span, input)| {
            let input = normalize_input(input, syntax, owners, true);
            let Input::Sql { text, .. } = input else {
                return None;
            };
            super::super::super::embedded::has_diagnostic_leading_statement(&text).then(|| {
                let line = crate::codebase::ts_source::byte_offset_to_line(syntax.source, span.0 as usize);
                (span, line, text)
            })
        })
        .collect()
}
