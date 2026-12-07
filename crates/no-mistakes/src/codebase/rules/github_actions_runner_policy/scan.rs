use super::workflow_yaml;
use crate::codebase::rules::suppress_domain_findings_with_sources;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::{
    finding::RuleFinding,
    suppression::{SuppressedFinding, SuppressionTarget},
};
use no_mistakes_rules_actions::runner_policy::{
    options::CompiledOptions,
    policy::RestrictedActionBudget,
    scan::{scan_loaded_workflow, WorkflowScan},
};
use std::path::Path;

pub(super) fn classify_suppression(
    root: &Path,
    sources: &SourceStore,
    finding: &RuleFinding,
    advisory: bool,
) -> Option<SuppressedFinding> {
    let mut candidate = vec![finding];
    let mut suppressed =
        suppress_domain_findings_with_sources(root, &mut candidate, sources, |item| {
            SuppressionTarget {
                domain: "filesystem",
                rule: &item.rule,
                file: &item.file,
                line: Some(item.line),
                reason: &item.message,
                identity: None,
            }
        });
    suppressed.pop().map(|mut record| {
        record.native_advisory = advisory;
        record
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(super) fn scan_workflow(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    opts: &CompiledOptions,
    policy: Unanalyzable,
) -> WorkflowScan {
    scan_workflow_with_message(root, path, rel, sources, opts, policy, None)
}

pub(super) fn scan_workflow_with_message(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    message_override: Option<&str>,
) -> WorkflowScan {
    scan_workflow_with_budget_and_message(
        root,
        path,
        rel,
        sources,
        opts,
        policy,
        (RestrictedActionBudget::default(), message_override),
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(super) fn scan_workflow_with_budget(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    restricted_action_budget: RestrictedActionBudget,
) -> WorkflowScan {
    scan_workflow_with_budget_and_message(
        root,
        path,
        rel,
        sources,
        opts,
        policy,
        (restricted_action_budget, None),
    )
}

fn scan_workflow_with_budget_and_message(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    (restricted_action_budget, message_override): (RestrictedActionBudget, Option<&str>),
) -> WorkflowScan {
    let loaded = workflow_yaml::load(root, path, sources);
    let suppress =
        |item: &RuleFinding, advisory: bool| classify_suppression(root, sources, item, advisory);
    scan_loaded_workflow(
        rel,
        loaded.as_deref().map_err(|err| err.as_ref()),
        opts,
        policy,
        restricted_action_budget,
        message_override,
        Some(&suppress),
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
