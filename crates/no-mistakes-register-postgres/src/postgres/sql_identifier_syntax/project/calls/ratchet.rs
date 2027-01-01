pub(super) fn ratchet_members(syntax: &mut Syntax, owners: &Owners<'_>, output: &mut FileFacts) {
    // A filtered literal still owns its exemption, even beside another query.
    output.literal_member_spans = std::mem::take(&mut syntax.literal_member_spans);
    for (span, input) in syntax.ratchet_members.take().into_iter().flatten() {
        if syntax
            .recovery
            .sinks
            .values()
            .any(|sinks| sinks.contains(&span))
        {
            continue;
        }
        let line = no_mistakes_core::codebase::ts_source::byte_offset_to_line(syntax.source, span.0 as usize);
        let out = &mut output.ratchet_members;
        let mut push = |text: Option<&str>| {
            if text.is_none_or(super::super::super::embedded::baseline_statement) {
                out.push((span, line, text.map(str::to_owned)));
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
                    if syntax.literal_bindings.contains(&binding) {
                        output.literal_member_spans.push(span);
                    }
                    if syntax.non_query_objects.contains(&binding) {
                        continue;
                    }
                    if let Some(text) = syntax.member_literals.get(&binding) {
                        push(Some(text));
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
                    if syntax.initializer_sql.contains(&binding) {
                        output.initializer_members.push((span, line));
                    }
                    for item in syntax
                        .constants
                        .get(&binding)
                        .into_iter()
                        .chain(syntax.ratchet_constants.get(&binding).into_iter().flatten())
                    {
                        match item {
                            Input::Sql { text, .. } => push(Some(text)),
                            // Imported and initialized aliases are expanded separately.
                            Input::Reference(at)
                                if owners.get(at).is_some_and(|owner| {
                                    owner.runtime
                                        && (owner.imported
                                            || syntax
                                                .ratchet_init_spans
                                                .contains_key(&(owner.span.start, owner.span.end)))
                                }) => {}
                            _ => push(None),
                        }
                    }
                }
            }
            Input::Sql { text, .. } => push(Some(&text)),
            Input::Unknown => out.push((span, line, None)),
            Input::Recovered(_) => {}
        }
    }
}
