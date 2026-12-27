use super::file_facts::transaction_file_facts;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, ResolvedCallSite, TsFactLookup};
use no_mistakes_core::codebase::rules::analysis_policy::AnalysisDiagnostics;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::config::v2::schema::NoMistakesConfig;
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::host::ConfiguredModule;
use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::{
    self, options, TransactionApplication, TransactionFileFacts, TransactionRuleHost,
};
use std::path::Path;

type ResolveModule<'a> = dyn Fn(&Path, &str) -> ConfiguredModule + Sync + 'a;

use no_mistakes_rules_queues::queue_no_enqueue_in_transaction::RULE_ID;

pub(super) fn validate_options(
    rule: &no_mistakes_core::config::v2::schema::RuleDef,
) -> Result<std::collections::BTreeSet<String>> {
    rule.strict_rule_options::<options::Options>()?
        .targets()
        .map(drop)?;
    Ok(Default::default())
}

struct NoMistakesTransactionHost<'a> {
    resolve: &'a ResolveModule<'a>,
    graph: &'a DepGraph,
    facts: &'a CheckFactMap,
}

impl TransactionRuleHost for NoMistakesTransactionHost<'_> {
    type Site = ResolvedCallSite;

    fn configured_module(&self, from: &Path, specifier: &str) -> ConfiguredModule {
        (self.resolve)(from, specifier)
    }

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
        self.graph.resolved_import_file(from, specifier)
    }
}

pub(crate) fn check(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    facts: &CheckFactMap,
    resolve: &ResolveModule<'_>,
) -> Result<AnalysisDiagnostics> {
    let root = normalize_path(root);
    let mut prepared = Vec::new();
    for application in config.rule_applications(RULE_ID) {
        let options = application.try_rule_options::<options::Options>()?;
        let policy = config.effective_rule_analysis(application)?.unanalyzable;
        let files = no_mistakes_core::codebase::rules::host::selected_rule_files(
            &root,
            config,
            application,
            facts.graph_file_universe(),
        )?;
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
    let host = NoMistakesTransactionHost {
        graph,
        facts,
        resolve,
    };
    Ok(queue_no_enqueue_in_transaction::check(
        &root,
        &applications,
        &host,
    ))
}
