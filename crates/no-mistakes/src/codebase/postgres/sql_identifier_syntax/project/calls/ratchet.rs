pub(super) fn ratchet_members(syntax: &mut Syntax, owners: &Owners<'_>, output: &mut FileFacts) {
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
        let out = &mut output.ratchet_members;
        let mut push = |text: &str| {
            if super::super::super::embedded::baseline_statement(text) {
                out.push((span, line, Some(text.to_owned())));
            }
        };
        match input {
            Input::Reference(reference) => {
                if let Some(binding) = owners.get(&reference).filter(|b| b.imported && b.runtime) {
                    if !syntax.member_builders.contains(&reference) {
                        output
                            .member_imports
                            .push((out.len(), binding.name.clone()));
                    }
                    out.push((span, line, None));
                } else if let Some(binding) = local_binding_span(owners, reference) {
                    if syntax.member_builders.contains(&reference) {
                        // The binding describes the function, not its return value.
                        out.push((span, line, None));
                        continue;
                    }
                    if syntax.non_query_objects.contains(&binding) {
                        continue;
                    }
                    if let Some(text) = syntax.member_literals.get(&binding) {
                        push(text);
                        continue;
                    }
                    // Alias targets are expanded separately. An opaque initializer
                    // must keep the file's existing allowances during refresh.
                    if syntax.ratchet_init_spans.contains_key(&binding)
                        && !syntax.ratchet_constant_aliases.contains_key(&binding)
                        && !syntax.constants.contains_key(&binding)
                        && !syntax.ratchet_constants.contains_key(&binding)
                    {
                        out.push((span, line, None));
                        continue;
                    }
                    for item in syntax
                        .constants
                        .get(&binding)
                        .into_iter()
                        .chain(syntax.ratchet_constants.get(&binding).into_iter().flatten())
                    {
                        if let Input::Sql { text, .. } = item {
                            push(text);
                        }
                    }
                }
            }
            Input::Sql { text, .. } => push(&text),
            Input::Unknown => out.push((span, line, None)),
            Input::Recovered(_) => {}
        }
    }
}
