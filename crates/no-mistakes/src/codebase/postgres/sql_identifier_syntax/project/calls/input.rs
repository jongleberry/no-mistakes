fn normalize_input(mut value: Input, syntax: &Syntax, owners: &Owners<'_>) -> Input {
    if let Input::Reference(reference) = value {
        value = owners
            .get(&reference)
            .filter(|binding| !binding.imported && binding.runtime)
            .and_then(|binding| {
                syntax
                    .constants
                    .get(&(binding.span.start, binding.span.end))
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
            let input = normalize_input(input, syntax, owners);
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
