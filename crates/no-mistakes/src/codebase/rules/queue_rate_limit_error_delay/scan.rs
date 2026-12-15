use super::judge::call_arguments;
use super::matching::{classify_site_targets, has_local_value_export_target};
use super::options::Target;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::dependencies::graph::{DepGraph, TsFactLookup};
use crate::codebase::rules::analysis_policy::AnalysisDiagnostics;
use crate::codebase::rules::no_single_enqueue_in_loop::modules::ResolvedModules;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use crate::config::v2::Unanalyzable;
use anyhow::Result;
use no_mistakes_rules_queues::queue_rate_limit_error_delay::{
    evaluate::{Call, Rule},
    format::unanalyzable_finding,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub(super) struct ScanInput<'a> {
    pub(super) root: &'a Path,
    pub(super) config: &'a NoMistakesConfig,
    pub(super) application: &'a RuleDef,
    pub(super) policy: Unanalyzable,
    pub(super) targets: &'a [Target],
    pub(super) graph: &'a DepGraph,
    pub(super) facts: &'a CheckFactMap,
    pub(super) resolved: &'a ResolvedModules,
}

pub(super) fn scan(input: &ScanInput<'_>) -> Result<AnalysisDiagnostics> {
    let ScanInput {
        root,
        config,
        application,
        policy,
        targets,
        graph,
        facts,
        resolved,
    } = *input;
    let selected = selected_files(root, config, application, facts)?;
    let mut diagnostics = AnalysisDiagnostics::default();
    collect_parse_failures(
        root,
        application,
        policy,
        &selected,
        facts,
        &mut diagnostics,
    );
    let rule = Rule {
        root,
        prefix: application.message.as_deref(),
        policy,
        targets,
    };
    for site in graph.resolved_call_sites() {
        if !matches!(
            site.invocation,
            InvocationKind::Construct | InvocationKind::Call
        ) {
            continue;
        }
        let file = crate::codebase::ts_resolver::normalize_path(&site.file);
        if !selected.contains(&file) {
            continue;
        }
        let Some(ts_facts) = facts.get_ts_facts(&file) else {
            continue;
        };
        let call_args = call_arguments(ts_facts, site.offset);
        let classified = classify_site_targets(graph, targets, site, resolved);
        rule.evaluate(
            Call {
                source_callee: &site.source_callee,
                line: site.line,
                invocation: site.invocation,
                unknown: site.has_unknown_target(),
                imports: &ts_facts.imported_bindings,
                file: &file,
                args: call_args,
            },
            classified,
            || has_local_value_export_target(site),
            &mut diagnostics,
        );
    }
    Ok(diagnostics)
}

fn collect_parse_failures(
    root: &Path,
    application: &RuleDef,
    policy: Unanalyzable,
    selected: &HashSet<PathBuf>,
    facts: &CheckFactMap,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let mut files: Vec<&PathBuf> = selected.iter().collect();
    files.sort();
    for file in files {
        let Some(ts_facts) = facts.get_ts_facts(file) else {
            continue;
        };
        let reason = ts_facts
            .parse_error
            .as_deref()
            .or(ts_facts.operational_error.as_deref());
        if let Some(reason) = reason {
            let detail = format!("file could not be parsed: {reason}");
            diagnostics.unanalyzable(
                policy,
                unanalyzable_finding(root, application.message.as_deref(), file, 1, None, &detail),
            );
        }
    }
}

fn selected_files(
    root: &Path,
    config: &NoMistakesConfig,
    application: &RuleDef,
    facts: &CheckFactMap,
) -> Result<HashSet<PathBuf>> {
    let files =
        super::super::selected_rule_files(root, config, application, facts.graph_file_universe())?;
    Ok(files
        .into_iter()
        .map(|path| crate::codebase::ts_resolver::normalize_path(&path))
        .collect())
}
