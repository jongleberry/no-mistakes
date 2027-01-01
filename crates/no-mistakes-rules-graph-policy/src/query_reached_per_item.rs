//! Per-item policies project parser-owned positions and canonical call traces.
mod accounting;
mod callback_params;
mod candidate_policy;
mod candidates;
#[doc(hidden)]
pub mod config;
mod effect;
mod prerequisites;
mod recursion;
pub(crate) mod traces;

use crate::call_site_allow as allow;
use anyhow::Result;
pub use config::validate_rule;
use config::{exempt, Options, Sinks};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::{
    DepGraph, NodeId, ResolvedCallSite, TsFactLookup,
};
pub(crate) use no_mistakes_core::codebase::rules::query_reached_per_item::languages;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::Path;
use traces::source_node;

struct EffectCheck<'a> {
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub application: &'a no_mistakes_core::config::v2::schema::RuleDef,
    pub options: &'a Options,
    pub graph: &'a DepGraph,
    pub facts: &'a CheckFactMap,
    pub sources: Option<&'a no_mistakes_core::codebase::ts_source::SourceStore>,
    pub session: Option<&'a no_mistakes_core::codebase::analysis_session::AnalysisSession>,
    pub filter: &'a no_mistakes_core::codebase::rules::path_filter::RulePathFilter,
    pub audit: &'a no_mistakes_core::codebase::rules::allow_audit::AllowAudit,
    pub scoped_sites: &'a [(
        &'a ResolvedCallSite,
        &'a no_mistakes_core::codebase::dependencies::extract::PerItemCall,
    )],
    pub param_index: &'a callback_params::PerItemParamIndex,
    pub table_calls: &'a callback_params::TableCalls<'a>,
    pub known_imports:
        &'a no_mistakes_core::fx::FxHashMap<&'a str, no_mistakes_core::fx::FxHashSet<&'a str>>,
    pub unanalyzable: no_mistakes_core::config::v2::Unanalyzable,
}

pub const RULE_ID: &str = "query-reached-per-item";
const SINK_SITES_METRIC: &str = "query_reached_per_item.sink_sites";

pub fn check_with_graph_and_session(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    facts: &CheckFactMap,
    sources: Option<&no_mistakes_core::codebase::ts_source::SourceStore>,
    session: Option<&no_mistakes_core::codebase::analysis_session::AnalysisSession>,
    suppressed: &mut Vec<no_mistakes_rule_kernel::suppression::SuppressedFinding>,
) -> Result<Vec<RuleFinding>> {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(root);
    let root = root.as_path();
    let mut findings = Vec::new();
    for application in config.rule_applications(RULE_ID) {
        let options: Options = application.try_rule_options()?;
        config::validate(&options, config)?;
        let filter = allow::filter(root, config, application, sources)?;
        let audit = no_mistakes_core::codebase::rules::allow_audit::AllowAudit::new_files(
            root,
            config,
            application,
            sources,
            "allow",
            options.allow.len(),
        );
        prerequisites::require_sources(graph, facts, &filter, session)?;
        let scoped_sites = candidates::select(graph, facts, &filter);
        let param_index =
            callback_params::PerItemParamIndex::build(root, config, graph, facts, session);
        let observer = no_mistakes_core::diagnostics::current();
        let table_calls = callback_params::select_table_calls(graph, facts);
        let unanalyzable = config.effective_rule_analysis(application)?.unanalyzable;
        let effects = if scoped_sites.is_empty()
            && table_calls.is_empty()
            && !param_index.has_any()
            && !options.check_recursion
            && graph.parse_errors().next().is_none()
        {
            if let Some(observer) = &observer {
                observer.increment(SINK_SITES_METRIC, 0);
            }
            &[]
        } else {
            options.effects.as_slice()
        };
        let known_imports = callback_params::known_imports(config, effects);
        let effect_ctx = EffectCheck {
            root,
            config,
            application,
            options: &options,
            graph,
            facts,
            sources,
            session,
            filter: &filter,
            audit: &audit,
            scoped_sites: &scoped_sites,
            param_index: &param_index,
            table_calls: &table_calls,
            known_imports: &known_imports,
            unanalyzable,
        };
        for kind in effects {
            effect::check_effect(&effect_ctx, kind, &mut findings)?;
        }
        findings.extend(
            allow::finish(root, facts, sources, &filter, &options.allow, &audit)
                .into_iter()
                .chain(languages::collect(
                    root,
                    config,
                    application,
                    &options,
                    &audit,
                    session,
                )?)
                .map(|finding| traces::Pending::new(0, finding)),
        );
    }
    traces::label_findings(&mut findings);
    Ok(callback_params::account_downstream(
        root, sources, findings, suppressed,
    ))
}

#[cfg(test)]
mod allow_tests;
#[cfg(test)]
mod prepared_tests;
#[cfg(test)]
mod recursion_tests;
#[cfg(test)]
mod tests;
