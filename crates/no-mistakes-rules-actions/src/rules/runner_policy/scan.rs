use super::super::host::ActionsRuleHost;
use super::workflow_yaml;
use crate::runner_policy::{
    options::CompiledOptions,
    policy::RestrictedActionBudget,
    scan::{scan_loaded_workflow, WorkflowScan},
};
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

#[cfg(test)]
mod tests;

pub(super) fn scan_workflow_with_message(
    host: &impl ActionsRuleHost,
    path: &Path,
    rel: &str,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    message_override: Option<&str>,
) -> WorkflowScan {
    let loaded = workflow_yaml::load(host, path);
    let suppress = |item: &RuleFinding, advisory: bool| host.classify_suppression(item, advisory);
    scan_loaded_workflow(
        rel,
        loaded.as_deref().map_err(|err| err.as_ref()),
        opts,
        policy,
        RestrictedActionBudget::default(),
        message_override,
        Some(&suppress),
    )
}
