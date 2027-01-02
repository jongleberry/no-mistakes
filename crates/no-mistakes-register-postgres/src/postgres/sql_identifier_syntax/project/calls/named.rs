use super::{
    normalize_input, EmbeddedSqlOptions, FileFacts, Owners, SqlCall, Syntax, TypeScriptModuleFacts,
};
use no_mistakes_core::fx::FxHashSet;

pub(in super::super) fn targets(
    syntax: &mut Syntax<'_>,
    module: &TypeScriptModuleFacts,
    profiles: &[EmbeddedSqlOptions],
) {
    let ids = module
        .imports
        .iter()
        .filter(|import| {
            !import.type_only
                && profiles.iter().any(|profile| {
                    !profile.import_specifier.is_empty()
                        && profile.import_specifier != import.specifier
                        && profile.has_selected_executor_names()
                })
        })
        .flat_map(|import| &import.bindings)
        .filter(|binding| !binding.type_only && binding.kind == "named")
        .map(|binding| binding.binding_id)
        .collect::<FxHashSet<_>>();
    for binding in &module.bindings {
        if ids.contains(&binding.id) {
            syntax.named_targets.extend(
                binding
                    .references
                    .iter()
                    .map(|r| (r.span.start, r.span.end)),
            );
        }
    }
}

pub(in super::super) fn collect(
    output: &mut FileFacts,
    profile: &EmbeddedSqlOptions,
    syntax: &Syntax<'_>,
    owners: &Owners<'_>,
    source: &str,
) {
    if profile.import_specifier.is_empty() || !profile.has_selected_executor_names() {
        return;
    }
    for call in &syntax.calls {
        let Some((root, parts)) = &call.callee else {
            continue;
        };
        if parts.len() != 1 || !syntax.named_targets.contains(root) {
            continue;
        }
        let binding = owners[root];
        output.named_calls.push((
            output.profiles.len(),
            binding.name.clone(),
            SqlCall {
                span: call.span,
                line: no_mistakes_core::codebase::ts_source::byte_offset_to_line(
                    source,
                    call.span.0 as usize,
                ),
                input: normalize_input(call.input.clone(), syntax, owners),
            },
        ));
    }
}
