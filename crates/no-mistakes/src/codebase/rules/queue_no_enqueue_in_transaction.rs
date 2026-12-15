use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::{DepGraph, ImportTarget, ResolvedCallSite, TsFactLookup};
use crate::codebase::rules::analysis_policy::AnalysisDiagnostics;
use crate::codebase::rules::queue_call_graph_host::transaction_file_facts;
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::schema::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::{
    self, options, TransactionApplication, TransactionFileFacts, TransactionRuleHost,
};
use std::path::Path;

pub use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::RULE_ID;

pub(crate) fn validate_options(rule: &crate::config::v2::schema::RuleDef) -> Result<()> {
    rule.strict_rule_options::<options::Options>()?
        .targets()
        .map(drop)
}

struct NoMistakesTransactionHost<'a> {
    graph: &'a DepGraph,
    facts: &'a CheckFactMap,
}

impl TransactionRuleHost for NoMistakesTransactionHost<'_> {
    type Site = ResolvedCallSite;

    fn call_sites_in_file(&self, file: &Path) -> &[Self::Site] {
        self.graph.call_sites_in_file(file)
    }

    fn clean_file_facts(&self, file: &Path) -> Option<TransactionFileFacts<'_>> {
        self.facts
            .get_ts_facts(file)
            .filter(|f| f.parse_error.is_none() && f.operational_error.is_none())
            .map(transaction_file_facts)
    }

    fn resolve_import_file(&self, from: &Path, specifier: &str) -> Option<&Path> {
        match self.graph.import_targets.get(from).and_then(|m| m.get(specifier)) {
            Some(ImportTarget::File(target)) => Some(target.as_path()),
            _ => None,
        }
    }
}

pub(crate) fn check(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    facts: &CheckFactMap,
) -> Result<AnalysisDiagnostics> {
    let root = normalize_path(root);
    let mut prepared = Vec::new();
    for application in config.rule_applications(RULE_ID) {
        let options = application.try_rule_options::<options::Options>()?;
        let policy = config.effective_rule_analysis(application)?.unanalyzable;
        let files =
            super::selected_rule_files(&root, config, application, facts.graph_file_universe())?;
        prepared.push((application.message.as_deref(), policy, options, files));
    }
    let applications = prepared
        .iter()
        .map(|(message_prefix, policy, options, files)| {
            Ok(TransactionApplication {
                message_prefix: *message_prefix,
                policy: *policy,
                targets: options.targets()?,
                files: files.clone(),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let host = NoMistakesTransactionHost { graph, facts };
    Ok(queue_no_enqueue_in_transaction::check(
        &root,
        &applications,
        &host,
    ))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "queue_no_enqueue_in_transaction_tests.rs"]
mod tests;
