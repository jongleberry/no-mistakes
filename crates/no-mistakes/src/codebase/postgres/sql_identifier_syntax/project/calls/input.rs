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

fn collect_alias_chain(
    reference: Span,
    aliases: &FxHashMap<Span, Vec<Span>>,
    owners: &Owners<'_>,
) -> Vec<Span> {
    let mut chain = Vec::new();
    let mut pending = vec![reference];
    let mut seen = FxHashSet::default();
    while let Some(reference) = pending.pop() {
        if owners
            .get(&reference)
            .is_some_and(|b| b.imported && b.runtime)
        {
            chain.push(reference);
            continue;
        }
        let Some(binding) = local_binding_span(owners, reference) else {
            continue;
        };
        if !seen.insert(binding) {
            continue;
        }
        chain.push(reference);
        if let Some(targets) = aliases.get(&binding) {
            pending.extend(targets.iter().copied().rev());
        }
    }
    chain
}

pub(super) fn wanted_bindings(syntax: &mut Syntax, owners: &Owners<'_>) -> FxHashSet<Span> {
    let expand = syntax.ratchet_members.is_some();
    let mut wanted: FxHashSet<Span> = syntax
        .calls
        .iter()
        .map(|call| &call.input)
        .chain(
            syntax
                .ratchet_members
                .iter()
                .flatten()
                .map(|(_, input)| input),
        )
        .flat_map(|input| match input {
            Input::Reference(at) if expand => {
                collect_alias_chain(*at, &syntax.ratchet_constant_aliases, owners)
            }
            Input::Reference(at) => vec![*at],
            _ => Vec::new(),
        })
        .filter_map(|at| {
            owners
                .get(&at)
                .map(|binding| (binding.span.start, binding.span.end))
        })
        .collect();
    if let Some(members) = syntax.ratchet_members.take() {
        // A const binding does not freeze its object. Only trust the initial
        // keys when every runtime reference is a direct query argument.
        if !syntax.non_query_objects.is_empty() {
            let direct: FxHashSet<_> = members
                .iter()
                .filter_map(|(_, input)| match input {
                    Input::Reference(at) => Some(*at),
                    _ => None,
                })
                .collect();
            for (reference, owner) in owners {
                if owner.runtime && !direct.contains(reference) {
                    syntax
                        .non_query_objects
                        .remove(&(owner.span.start, owner.span.end));
                }
            }
        }
        let mut expanded = Vec::with_capacity(members.len());
        for (call_span, input) in members {
            let Input::Reference(reference) = input else {
                expanded.push((call_span, input));
                continue;
            };
            for reference in
                collect_alias_chain(reference, &syntax.ratchet_constant_aliases, owners)
            {
                if let Some(binding) = local_binding_span(owners, reference) {
                    wanted.insert(binding);
                }
                expanded.push((call_span, Input::Reference(reference)));
            }
        }
        syntax.ratchet_members = Some(expanded);
    }
    wanted
}

pub(super) fn ratchet_call_inits(
    syntax: &Syntax,
    owners: &Owners<'_>,
) -> std::collections::BTreeMap<Span, Vec<Span>> {
    let mut out: std::collections::BTreeMap<Span, Vec<Span>> = std::collections::BTreeMap::new();
    for (call_span, input) in syntax
        .calls
        .iter()
        .map(|call| (call.span, &call.input))
        .chain(
            syntax
                .ratchet_members
                .iter()
                .flatten()
                .map(|(span, input)| (*span, input)),
        )
    {
        let Input::Reference(reference) = *input else {
            continue;
        };
        if local_binding_span(owners, reference)
            .and_then(|binding| syntax.constants.get(&binding))
            .is_some_and(|input| matches!(input, Input::Sql { holes, .. } if holes.is_empty()))
        {
            continue;
        }
        let mut inits = Vec::new();
        for ref_span in collect_alias_chain(reference, &syntax.ratchet_constant_aliases, owners) {
            if let Some(binding) = local_binding_span(owners, ref_span) {
                if let Some(&init) = syntax.ratchet_init_spans.get(&binding) {
                    inits.push(init);
                }
            }
        }
        if !inits.is_empty() {
            out.entry(call_span).or_default().extend(inits);
        }
    }
    for inits in out.values_mut() {
        inits.sort_unstable();
        inits.dedup();
    }
    out
}
