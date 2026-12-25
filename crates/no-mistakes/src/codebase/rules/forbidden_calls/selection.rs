use super::super::call_policy::roots;
use super::config::{self, Options, Traversal};
use super::findings::finding_for_site_with_arguments;
use super::RULE_ID;
use crate::codebase::dependencies::graph::{
    mock_reach_keeps, DepGraph, GraphBuildPlan, NodeId, ResolvedCallSite,
};
use crate::config::v2::schema::RuleDef;
use crate::config::v2::NoMistakesConfig;
use crate::fx::FxHashMap;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod callbacks;
mod invocations;
use invocations::allowed_invocations;
mod sources;
use sources::{root_files, CallerSources};

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    let mut mock_boundaries = false;
    let mut call_module_lookup = false;
    for application in config.rule_applications(RULE_ID) {
        let Ok(options) = application.try_rule_options::<Options>() else {
            mock_boundaries = true;
            continue;
        };
        mock_boundaries |= matches!(options.traversal, Traversal::Transitive);
        call_module_lookup |= options
            .targets
            .iter()
            .any(|t| matches!(t, config::Target::ModuleExport(_)));
        call_module_lookup |= options
            .roots
            .iter()
            .any(|root| matches!(root, config::Root::Callback(_)));
    }
    config.rule_configured(RULE_ID).then(|| GraphBuildPlan {
        calls: true,
        call_module_lookup,
        imports: mock_boundaries,
        mock_boundaries,
        ..Default::default()
    })
}
pub(crate) fn check_with_graph(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    vitest: Option<&super::super::PreparedVitestProjectCatalog>,
    playwright: Option<&super::super::PreparedPlaywrightProjectCatalog>,
    graph_files: &[PathBuf],
    facts: Option<&dyn crate::codebase::dependencies::graph::TsFactLookup>,
) -> Result<AnalysisDiagnostics> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let mut output = AnalysisDiagnostics::default();
    for (index, application) in config.rule_applications(RULE_ID).into_iter().enumerate() {
        let options: Options = application.try_rule_options()?;
        let findings = check_application(ApplicationCheck {
            root: &root,
            config,
            application,
            index: application.resolved_application_index.unwrap_or(index + 1),
            options: &options,
            graph,
            vitest,
            playwright,
            graph_files,
            facts,
        })?;
        super::policy::route(config, application, findings, &mut output)?;
    }
    Ok(output)
}
struct ApplicationCheck<'a> {
    root: &'a Path,
    config: &'a NoMistakesConfig,
    application: &'a RuleDef,
    index: usize,
    options: &'a Options,
    graph: &'a DepGraph,
    vitest: Option<&'a super::super::PreparedVitestProjectCatalog>,
    playwright: Option<&'a super::super::PreparedPlaywrightProjectCatalog>,
    graph_files: &'a [PathBuf],
    facts: Option<&'a dyn crate::codebase::dependencies::graph::TsFactLookup>,
}
fn check_application<'a>(input: ApplicationCheck<'a>) -> Result<Vec<RuleFinding>> {
    let ApplicationCheck {
        root,
        config,
        application,
        index,
        options,
        graph,
        vitest: _,
        playwright: _,
        graph_files: _,
        facts,
    } = input;
    config::validate(options)?;
    let target_roots = super::super::target_roots(root, config, application);
    let (roots, unknown) = callbacks::expand(&input, &target_roots)?;
    if matches!(options.traversal, Traversal::Transitive) {
        super::super::graph_source_prerequisites::require_import_sources(
            RULE_ID, graph, &roots, None,
        )?;
    }
    let path_filter = super::super::path_filter::RulePathFilter::new(root, config, application)?;
    let mock_reach = matches!(options.traversal, Traversal::Transitive)
        .then(|| graph.mock_export_reach(&roots, options.max_depth));
    let source_nodes = if let Some(reach) = &mock_reach {
        reach.sources()
    } else {
        roots.iter().cloned().collect()
    };
    let invocations = allowed_invocations(&options.invocations);
    let label = application.name.as_deref().map_or_else(
        || format!("application #{index}"),
        |name| format!("{name}, application #{index}"),
    );
    let argument_facts = options
        .targets
        .iter()
        .any(|target| target.arguments().is_some())
        .then_some(facts)
        .flatten();
    let mut path_matches: FxHashMap<&Path, bool> = FxHashMap::default();
    let mut callers = CallerSources::new(&source_nodes);
    let mut findings = candidate_sites(graph, &roots, options, &path_filter)
        .into_iter()
        .filter(|site| invocations.contains(&site.invocation))
        .filter(|site| {
            let selected = |site: &'a ResolvedCallSite| {
                matches!(options.traversal, Traversal::File)
                    || *path_matches
                        .entry(site.file.as_path())
                        .or_insert_with(|| matches_path(&path_filter, &site.file))
            };
            callers.source(site, selected).is_some_and(|source| {
                mock_reach
                    .as_ref()
                    .is_none_or(|reach| mock_reach_keeps(reach, source, &site.file, site.offset))
            })
        })
        .filter_map(|site| {
            finding_for_site_with_arguments(
                root,
                application,
                &label,
                options,
                site,
                argument_facts
                    .and_then(|facts| facts.get_ts_facts(&site.file))
                    .and_then(|facts| super::arguments::for_call(facts, site.offset)),
                Some(graph),
            )
            .map(|finding| (site.offset, finding))
        })
        .collect::<Vec<_>>();
    for site in unknown {
        if path_filter.is_match(&site.file) {
            let finding =
                super::findings::render(root, application, &label, site, "unknown call".into());
            findings.push((site.offset, finding));
        }
    }
    Ok(super::findings::finish(findings))
}
fn candidate_sites<'a>(
    graph: &'a DepGraph,
    roots: &[NodeId],
    options: &Options,
    path_filter: &super::super::path_filter::RulePathFilter,
) -> Vec<&'a ResolvedCallSite> {
    if matches!(options.traversal, Traversal::File) {
        root_files(roots)
            .into_iter()
            .filter(|file| matches_path(path_filter, file))
            .flat_map(|file| graph.call_sites_in_file(&file))
            .collect()
    } else {
        graph.resolved_call_sites().iter().collect()
    }
}

fn matches_path(filter: &super::super::path_filter::RulePathFilter, file: &Path) -> bool {
    if let Some(observer) = crate::diagnostics::current() {
        observer.increment("forbidden_calls.path_filter_checks", 1);
    }
    filter.is_match(file)
}
