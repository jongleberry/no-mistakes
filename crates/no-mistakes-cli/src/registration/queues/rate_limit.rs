//! Require a positive delay when throwing or constructing a configured rate-limit error.

use super::file_facts::rate_limit_file_facts;
use anyhow::{bail, Result};
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, ResolvedCallSite, TsFactLookup};
use no_mistakes_core::codebase::rules::analysis_policy::AnalysisDiagnostics;
use no_mistakes_core::codebase::rules::host::GraphRuleRequest;
use no_mistakes_core::codebase::rules::host::{
    matches_resolved_candidate, module_catalog, resolve_modules, ModuleCatalog, ResolvedModules,
};
use no_mistakes_core::codebase::rules::rule_set::GraphRule;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rules_queues::queue_rate_limit_error_delay::{
    host::{RateLimitDelayHost, RateLimitFileFacts},
    matching::{classify, SiteTargetClassification},
    options::{validate, Options, Target},
    scan::{scan, ScanApplication},
};
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use no_mistakes_rules_queues::queue_rate_limit_error_delay::RULE_ID;

pub(crate) const RULE: GraphRule = GraphRule {
    validate: collect_application_errors,
    check,
};

fn check(
    request: &GraphRuleRequest<'_>,
    session: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    check_with_catalog(
        request.root,
        request.config,
        request.dependency_graph,
        request.shared,
        module_catalog(request.tsconfig_catalog, request.sources, session),
    )
}

fn collect_application_errors(rule: &RuleDef) -> Result<BTreeSet<String>> {
    let options = rule.strict_rule_options::<Options>()?;
    match validate(&options) {
        Ok(_) => Ok(BTreeSet::new()),
        Err(error) => Ok(BTreeSet::from([format!("{error:#}")])),
    }
}

struct NoMistakesRateLimitHost<'a> {
    graph: &'a DepGraph,
    facts: &'a CheckFactMap,
    resolved: &'a ResolvedModules,
}

impl RateLimitDelayHost for NoMistakesRateLimitHost<'_> {
    type Site = ResolvedCallSite;

    fn resolved_call_sites(&self) -> &[Self::Site] {
        self.graph.resolved_call_sites()
    }

    fn file_facts(&self, file: &Path) -> Option<RateLimitFileFacts<'_>> {
        self.facts.get_ts_facts(file).map(rate_limit_file_facts)
    }

    fn classify_site_targets<'a>(
        &self,
        targets: &'a [Target],
        site: &Self::Site,
    ) -> SiteTargetClassification<'a> {
        classify(targets, site.targets(), |target, candidate| {
            self.graph
                .candidate_matches_module_export(&target.module, &target.export, candidate)
                || self.resolved.files(&target.module).is_some_and(|files| {
                    matches_resolved_candidate(files, &target.export, candidate.target)
                })
        })
    }
}

pub(crate) fn check_with_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    catalog: Option<ModuleCatalog<'_>>,
) -> Result<AnalysisDiagnostics> {
    let mut prepared = Vec::new();
    for application in config.rule_applications(RULE_ID) {
        let policy = config.effective_rule_analysis(application)?.unanalyzable;
        let opts: Options = application.try_rule_options()?;
        let targets = validate(&opts)?;
        prepared.push((application, policy, targets));
    }
    if prepared.is_empty() {
        return Ok(AnalysisDiagnostics::default());
    }
    let Some(graph) = graph else {
        bail!("{RULE_ID} requires the canonical call graph");
    };
    let root = normalize_path(root);
    let specifiers = prepared
        .iter()
        .flat_map(|(_, _, targets)| targets.iter().map(|target| target.module.clone()));
    let resolved = resolve_modules(&root, specifiers, facts, catalog)?;
    let host = NoMistakesRateLimitHost {
        graph,
        facts,
        resolved: &resolved,
    };
    let mut diagnostics = AnalysisDiagnostics::default();
    for (application, policy, targets) in &prepared {
        let selected: HashSet<PathBuf> =
            no_mistakes_core::codebase::rules::host::selected_rule_files(
                &root,
                config,
                application,
                facts.graph_file_universe(),
            )?
            .into_iter()
            .map(|path| normalize_path(&path))
            .collect();
        diagnostics.append(scan(
            &ScanApplication {
                root: &root,
                message_prefix: application.message.as_deref(),
                policy: *policy,
                targets,
                selected_files: &selected,
            },
            &host,
        ));
    }
    no_mistakes_rule_kernel::finding::sort_findings(&mut diagnostics.findings);
    no_mistakes_rule_kernel::finding::sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}
