use super::{
    chain, helper_recovery, input, metadata, span, template_binds, typed, unwrap_ts_wrappers, walk,
    BindingPattern, Call, CallExpression, Constants, EmbeddedSqlOptions, Expression, FileFacts,
    FxHashMap, FxHashSet, Input, Program, Selection, Span, SqlCall, Syntax, TsFileFacts,
    VariableDeclaration, Visit,
};
use std::sync::Arc;
mod entry;
pub(crate) use entry::collect_with_scopes;
use entry::Declared;
fn collect_prepared(
    program: &Program<'_>,
    ts: &TsFileFacts,
    source: &str,
    profiles: &[EmbeddedSqlOptions],
    (declared_types, declared_factories): (&Declared, &Declared),
    scopes: &mut super::super::embedded::scoped_bindings::PreparedScopes,
    baseline_ratchet: bool,
) -> FileFacts {
    let Some(module) = ts.module_bindings.as_deref() else {
        return FileFacts::default();
    };
    let mut selections = profiles
        .iter()
        .map(|profile| {
            let mut selection = Selection::new(profile, module);
            selection.add_declared_factories(
                profile,
                module,
                declared_factories
                    .get(profile)
                    .map_or(&[][..], Vec::as_slice),
            );
            let types = declared_types.get(profile).map_or(&[][..], Vec::as_slice);
            let (typed_entries, unsupported, runtime, transports) =
                typed::collect(program, module, profile, &selection, types);
            if !profile.executor_type_names.is_empty() && source.contains("let") {
                let profile_scope = scopes.entry(profile.clone()).or_insert_with(|| {
                    super::super::embedded::scoped_bindings::collect(program, profile)
                });
                for binding in &module.bindings {
                    for reference in &binding.references {
                        if profile_scope
                            .executors
                            .delayed_reference(reference.span.start)
                        {
                            selection
                                .delayed_receivers
                                .insert((reference.span.start, reference.span.end));
                            selection.delayed_bindings.insert(binding.id);
                        }
                    }
                }
            }
            selection.typed = typed_entries;
            selection.runtime = runtime;
            selection.transports = transports;
            selection.unsupported.extend(unsupported);
            selection
        })
        .collect::<Vec<_>>();
    let mut syntax = Syntax {
        source,
        recovery_bindings: helper_recovery::lower::Bindings::new(module),
        recover_helpers: true,
        metadata: metadata::Metadata::new(module, &selections),
        template_binds: template_binds::TemplateBinds::new(module, source),
        loose_query: profiles.iter().any(|profile| {
            profile.import_specifier.is_empty()
                && profile.executor_names.iter().any(|name| name == "query")
        }),
        scoped_member_advisory: profiles.iter().any(|profile| {
            !profile.import_specifier.is_empty()
                && profile.executor_names.iter().any(|name| name == "query")
        }),
        ratchet_members: baseline_ratchet.then(Vec::new),
        ..Default::default()
    };
    for selection in &selections {
        for binding in &module.bindings {
            for reference in &binding.references {
                let at = (reference.span.start, reference.span.end);
                if selection.typed.contains(&binding.id) {
                    syntax.typed_targets.insert(at);
                }
                if selection.selected.contains(&binding.id) || selection.typed.contains(&binding.id)
                {
                    syntax.targets.insert(at);
                }
                if selection.namespaces.contains(&binding.id)
                    || selection.typed.contains(&binding.id)
                {
                    syntax
                        .namespace_targets
                        .entry(at)
                        .or_default()
                        .insert("query".to_string());
                }
            }
        }
    }
    aliases::detached::collect(program, module, profiles, &mut selections, &mut syntax);
    aliases::collect(program, module, &mut selections, &mut syntax);
    super::choice::prepare(program, module, &mut selections, &mut syntax);
    calls::named::targets(&mut syntax, module, profiles);
    syntax.visit_program(program);
    syntax.safe_parameterized = template_binds::safe_constants(module, &syntax.calls);
    // A const object may change or escape through other runtime references.
    // Type-only references cannot change the initial keys.
    let direct = direct_member_arguments(&syntax);
    let mut owners = FxHashMap::default();
    for binding in &module.bindings {
        for usage in &binding.references {
            let at = (usage.span.start, usage.span.end);
            owners.insert(at, binding);
            if usage.runtime && direct.as_ref().is_some_and(|args| !args.contains(&at)) {
                syntax
                    .non_query_objects
                    .remove(&(binding.span.start, binding.span.end));
            }
        }
    }
    let wanted = calls::wanted_bindings(&mut syntax, &owners);
    if !wanted.is_empty() {
        Constants {
            wanted: &wanted,
            syntax: &mut syntax,
        }
        .visit_program(program);
    }
    if let Some(observer) = no_mistakes_core::diagnostics::current() {
        observer.increment("postgres.sql_identifier.syntax_files", 1);
        observer.increment(
            "postgres.sql_identifier.syntax_inputs",
            (syntax.calls.len() + syntax.constants.len()) as u64,
        );
    }
    let mut output = FileFacts::default();
    for (profile, selection) in profiles.iter().zip(&selections) {
        if !profile.selects_executors() {
            output.profiles.push((profile.clone(), Vec::new()));
            continue;
        }
        let key = Arc::new(profile.clone());
        if !selection.factories.is_empty() {
            syntax
                .recovery
                .factories
                .insert(Arc::clone(&key), selection.factories.clone());
        }
        syntax.recovery.executors.insert(
            Arc::clone(&key),
            selection
                .selected
                .union(&selection.typed)
                .filter(|id| !selection.unsupported.contains(id))
                .copied()
                .chain(selection.detached_executors.iter().copied())
                .collect(),
        );
        let (calls, trusted) = calls::project(profile, selection, module, &syntax, &owners, source);
        syntax.recovery.sinks.insert(key, trusted);
        calls::named::collect(&mut output, profile, &syntax, &owners, source);
        output.profiles.push((profile.clone(), calls));
    }
    output.ratchet_call_inits = calls::ratchet_call_inits(&syntax, &owners);
    calls::ratchet_members(&mut syntax, &owners, &mut output);
    for binding in module.bindings.iter().filter(|b| b.scope_id == 0) {
        if let Some(text) = syntax
            .member_literals
            .remove(&(binding.span.start, binding.span.end))
        {
            output.member_literals.insert(binding.name.clone(), text);
        }
    }
    syntax.finish(module, &selections, &mut output, program, source);
    output
}

mod aliases;
mod calls;
mod demand;

fn direct_member_arguments(syntax: &Syntax) -> Option<FxHashSet<Span>> {
    if syntax.non_query_objects.is_empty() {
        return None;
    }
    Some(
        syntax
            .ratchet_members
            .as_ref()?
            .iter()
            .filter_map(|(_, input)| match input {
                Input::Reference(at) => Some(*at),
                _ => None,
            })
            .collect(),
    )
}
