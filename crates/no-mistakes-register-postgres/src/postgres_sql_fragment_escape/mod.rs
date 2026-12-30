//! Cross-file writes, rebinds, and namespace escapes of exported SQL fragments.
mod alias;
mod dynamic;
mod fragments;
mod gap_reachability;
mod import_resolution;
mod load_gap;
pub(crate) use import_resolution::FragmentImportResolution;
mod modules;
mod mutate;
mod names;
mod namespace_uses;
mod relevance;
mod resolve;
mod scan;
mod scan_file;
mod source_text;
mod tags;
mod visible;
mod writes;

#[cfg(test)]
#[path = "tests/mod.rs"]
mod coverage_tests;

use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::check_outcome::CheckFailure;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::config::v2::{NoMistakesConfig, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub(crate) struct FragmentEscapeCheck {
    pub findings: Vec<RuleFinding>,
    pub gaps: Vec<CheckFailure>,
    /// Gaps that some application advises on and none fails on.
    pub advisories: Vec<RuleFinding>,
    /// Files with a gap that does not fail; they are not fully judged either.
    pub unjudged: Vec<std::path::PathBuf>,
}

pub(crate) use no_mistakes_postgres_rules::sql_fragment_escape::Options;
pub use no_mistakes_postgres_rules::sql_fragment_escape::RULE_ID;
use no_mistakes_postgres_rules::sql_fragment_escape::{
    ambient, fact_reads, has_trusted_tags, text,
};
pub(crate) fn demands_analysis(config: &NoMistakesConfig) -> bool {
    config.rule_applications(RULE_ID).iter().any(|application| {
        application
            .try_rule_options::<Options>()
            .map_or(true, |options| has_trusted_tags(&options.trusted_sql_tags))
    })
}

pub(crate) fn check_with_graph(
    root: &Path,
    config: &NoMistakesConfig,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    sources: Option<&no_mistakes_core::codebase::ts_source::SourceStore>,
    resolution: Option<&FragmentImportResolution<'_>>,
) -> Result<FragmentEscapeCheck> {
    let applications = config.rule_applications(RULE_ID);
    if applications.is_empty() {
        return Ok(FragmentEscapeCheck {
            findings: Vec::new(),
            gaps: Vec::new(),
            advisories: Vec::new(),
            unjudged: Vec::new(),
        });
    }
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(root);
    let mut findings = Vec::new();
    let mut gaps = Vec::new();
    let mut advised = Vec::new();
    let mut unjudged = Vec::new();
    for application in applications {
        let policy = config.effective_rule_analysis(application)?.unanalyzable;
        let opts: Options = application.try_rule_options()?;
        let filter = super::path_filter::RulePathFilter::new(&root, config, application)?;
        let mut next = scan::scan(
            &root,
            &opts.trusted_sql_tags,
            graph,
            facts,
            sources,
            resolution.map(|projection| projection as &dyn import_resolution::FragmentResolver),
        );
        next.findings.retain(|finding| {
            filter.is_match(&no_mistakes_invocation::RepoPath::resolve_native_path(
                &root,
                Path::new(&finding.file),
            ))
        });
        next.gaps
            .retain(|gap| gap.file.as_ref().is_none_or(|file| filter.is_match(file)));
        findings.extend(next.findings);
        if matches!(policy, Unanalyzable::Ignore | Unanalyzable::Advise) {
            unjudged.extend(next.gaps.iter().filter_map(|gap| gap.file.clone()));
        }
        match policy {
            Unanalyzable::Ignore => {}
            Unanalyzable::Advise => advised.extend(next.gaps),
            Unanalyzable::Report | Unanalyzable::Error => gaps.extend(next.gaps),
        }
    }
    super::sort_findings(&mut findings);
    gaps.sort();
    gaps.dedup();
    advised.sort();
    advised.dedup();
    let advisories = advised
        .into_iter()
        .filter(|gap| gaps.binary_search(gap).is_err())
        .map(|gap| advisory(&root, gap))
        .collect();
    Ok(FragmentEscapeCheck {
        findings,
        gaps,
        advisories,
        unjudged,
    })
}

fn advisory(root: &Path, gap: CheckFailure) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.to_string(),
        file: gap
            .file
            .map(|file| no_mistakes_core::codebase::ts_source::relative_slash_path(root, &file))
            .unwrap_or_default(),
        line: 1,
        message: gap.message,
        import: None,
        target: Some("unanalyzable".to_string()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}
