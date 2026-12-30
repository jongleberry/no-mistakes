use super::config::{self, Options, Traversal};
use super::findings::finding_for_site_with_arguments;
use super::RULE_ID;
use anyhow::Result;
use no_mistakes_core::codebase::dependencies::graph::{
    mock_reach_keeps, DepGraph, GraphBuildPlan, NodeId, ResolvedCallSite,
};
use no_mistakes_core::codebase::rules::call_policy::roots;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::fx::FxHashMap;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod callbacks;
mod components;
mod invocations;
mod native;
mod native_validation;
use invocations::allowed_invocations;
mod sources;
use sources::{root_files, CallerSources};

mod plan;
pub use plan::graph_plan;
pub fn check_with_graph(
    root: &Path,
    config: &NoMistakesConfig,
    graph: &DepGraph,
    vitest: Option<&no_mistakes_core::codebase::rules::PreparedVitestProjectCatalog>,
    playwright: Option<&no_mistakes_core::codebase::rules::PreparedPlaywrightProjectCatalog>,
    graph_files: &[PathBuf],
    facts: Option<&dyn no_mistakes_core::codebase::dependencies::graph::TsFactLookup>,
) -> Result<AnalysisDiagnostics> {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(root);
    let mut output = AnalysisDiagnostics::default();
    for (index, application) in config.rule_applications(RULE_ID).into_iter().enumerate() {
        let options: Options = application.try_rule_options()?;
        let findings = check_application(ApplicationCheck {
            root: &root,
            config,
            application,
            index,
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
    vitest: Option<&'a no_mistakes_core::codebase::rules::PreparedVitestProjectCatalog>,
    playwright: Option<&'a no_mistakes_core::codebase::rules::PreparedPlaywrightProjectCatalog>,
    graph_files: &'a [PathBuf],
    facts: Option<&'a dyn no_mistakes_core::codebase::dependencies::graph::TsFactLookup>,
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
    let target_roots = no_mistakes_core::codebase::rules::target_roots(root, config, application);
    if options.native() {
        return native::check(&input, &target_roots);
    }
    let (mut roots, unknown) = callbacks::expand(&input, &target_roots)?;
    if matches!(options.traversal, Traversal::Transitive) {
        no_mistakes_core::codebase::rules::graph_source_prerequisites::require_import_sources(
            RULE_ID, graph, &roots, None,
        )?;
    }
    let path_filter = no_mistakes_core::codebase::rules::path_filter::RulePathFilter::new(
        root,
        config,
        application,
    )?;
    let (gaps, loads) = components::select(&input, &mut roots, &path_filter);
    let mock_reach = matches!(options.traversal, Traversal::Transitive)
        .then(|| graph.mock_export_reach(&roots, options.max_depth, &loads));
    let source_nodes = if let Some(reach) = &mock_reach {
        reach.sources()
    } else {
        roots.iter().cloned().collect()
    };
    let invocations = allowed_invocations(&options.invocations);
    let label = super::findings::application_label(config, application, index);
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
        .filter(|site| {
            no_mistakes_core::codebase::dependencies::extract::is_indexable(&site.file)
                || no_mistakes_core::codebase::ts_source::is_component(&site.file)
        })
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
    findings.extend(gaps);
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
    path_filter: &no_mistakes_core::codebase::rules::path_filter::RulePathFilter,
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

fn matches_path(
    filter: &no_mistakes_core::codebase::rules::path_filter::RulePathFilter,
    file: &Path,
) -> bool {
    if let Some(observer) = no_mistakes_core::diagnostics::current() {
        observer.increment("forbidden_calls.path_filter_checks", 1);
    }
    filter.is_match(file)
}
