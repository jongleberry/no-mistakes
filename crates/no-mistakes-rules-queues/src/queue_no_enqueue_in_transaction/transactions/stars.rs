use super::super::analyze::Context;
use super::super::host::TransactionRuleHost;
use super::super::reexports::reaches_module;
use crate::call_graph::{CallSiteView, KnownTargetRef};
use no_mistakes_ts_facts::extract::{
    ImportedBinding, ImportedBindingKind, ValueCall, ValueExpression,
};
use no_mistakes_ts_facts::fx::FxHashMap;
use std::path::Path;

/// Only the graph can prove that all star sources agree on a local callable.
/// Keep checking module reachability because the callable itself may be configured.
pub(super) fn unrelated_star_call<H: TransactionRuleHost>(
    ctx: &Context<'_, H>,
    site: &H::Site,
    (module, export): (&str, &str),
) -> bool {
    site.targets().any(|candidate| {
        matches!(
            candidate.target,
            KnownTargetRef::ModuleExport {
                repository_target: Some(_),
                ..
            }
        )
    }) && star_sources(ctx, site.file(), module, export).is_some()
        && !reaches_module(
            ctx,
            site.file(),
            module,
            Some(export),
            &ctx.targets.transaction_modules,
        )
}

pub(super) fn unknown_star_call<H: TransactionRuleHost>(
    ctx: &Context<'_, H>,
    file: &Path,
    call: Option<&ValueCall>,
    imports: &FxHashMap<&str, &ImportedBinding>,
) -> bool {
    let Some(ValueExpression::Named {
        name,
        scope: None | Some(0),
        ..
    }) = call.map(|c| &c.callee)
    else {
        return false;
    };
    let Some(binding) = imports
        .get(name.as_str())
        .filter(|b| b.kind == ImportedBindingKind::Named)
    else {
        return false;
    };
    star_sources(ctx, file, &binding.specifier, &binding.imported).is_some_and(
        |(barrel, sources)| {
            // An uninstalled package contributes no names to the graph's export index.
            ctx.host
                .has_unknown_callable_export(barrel, &binding.imported)
                || sources
                    .iter()
                    .any(|source| ctx.host.resolve_import_file(barrel, source).is_none())
        },
    )
}

fn star_sources<'a, H: TransactionRuleHost>(
    ctx: &'a Context<'_, H>,
    file: &Path,
    module: &str,
    export: &str,
) -> Option<(&'a Path, &'a [String])> {
    let barrel = ctx.host.resolve_import_file(file, module)?;
    let facts = ctx.host.clean_file_facts(barrel)?;
    let head = export.split_once('.').map_or(export, |(head, _)| head);
    (!facts.star_reexport_specifiers.is_empty()
        && !facts
            .exported_bindings
            .iter()
            .any(|binding| binding.exported == head))
    .then_some((barrel, facts.star_reexport_specifiers))
}
