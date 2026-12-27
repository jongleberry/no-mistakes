use super::super::analyze::Context;
use super::super::host::TransactionRuleHost;
use super::super::reexports::reaches_module;
use crate::call_graph::{CallSiteView, KnownTargetRef};

/// Only the graph can prove that all star sources agree on a local callable.
/// Keep checking module reachability because the callable itself may be configured.
pub(super) fn unrelated_star_call<H: TransactionRuleHost>(
    ctx: &Context<'_, H>,
    site: &H::Site,
    (module, export): (&str, &str),
) -> bool {
    let Some(barrel) = ctx.host.resolve_import_file(site.file(), module) else {
        return false;
    };
    let head = export.split_once('.').map_or(export, |(head, _)| head);
    ctx.host.clean_file_facts(barrel).is_some_and(|facts| {
        !facts.star_reexport_specifiers.is_empty()
            && !facts
                .exported_bindings
                .iter()
                .any(|binding| binding.exported == head)
    }) && site.targets().any(|candidate| {
        matches!(
            candidate.target,
            KnownTargetRef::ModuleExport {
                repository_target: Some(_),
                ..
            }
        )
    }) && !reaches_module(
        ctx,
        site.file(),
        module,
        Some(export),
        &ctx.targets.transaction_modules,
    )
}
