//! Reject directory enumeration of the live repository reachable from test roots.
mod assets;
mod bun;
mod enumerators;
mod evaluate;
mod findings;
mod links;
mod node_loaders;
mod owned;
mod provenance;
mod reachable;
mod registry;
mod requires;
mod rust;
mod sources;
mod subprocess;

use anyhow::Result;
use no_mistakes_core::codebase::dependencies::extract::InvocationKind;
use no_mistakes_core::codebase::rules::call_policy::{site_source_node, SharedRoots};
use no_mistakes_core::codebase::rules::rule_set::{
    LiveScanGraphRequest, TestNoLiveRepositoryScanRule,
};
use no_mistakes_core::codebase::rules::test_no_live_repository_scan::{config, RULE_ID};
use no_mistakes_core::codebase::rules::{path_filter, target_roots};
use no_mistakes_core::perf_trace::trace;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::sort_findings;
use owned::Resolution;
use provenance::Verdict;

use config::Options;

pub(crate) static RULE: TestNoLiveRepositoryScanRule = TestNoLiveRepositoryScanRule {
    scan_rust_parsed: rust::scan_parsed,
    check_rust: rust::check_rust,
    check_native: rust::check_native,
    check_with_graph,
};

fn check_with_graph(request: LiveScanGraphRequest<'_>) -> Result<AnalysisDiagnostics> {
    let LiveScanGraphRequest {
        root,
        config,
        graph,
        vitest,
        graph_files,
        facts,
        tsconfig_catalog,
        prepared_graph,
        session,
    } = request;
    let resolution = Resolution::new(tsconfig_catalog, prepared_graph).with_session(session);
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(root);
    let mut diagnostics = AnalysisDiagnostics::default();
    let mut asset_paths = assets::AssetPaths::new(&root);
    let mut bun = None;
    let empty = bun::Catalog::default();
    for application in config.rule_applications(RULE_ID) {
        let options: Options = application.try_rule_options()?;
        options.validate()?;
        if options.language != config::Language::Typescript {
            continue;
        }
        let target_roots = target_roots(&root, config, application);
        let catalog = if options.roots.is_none() {
            if bun.is_none() {
                bun = Some(bun::Catalog::prepare(
                    &root,
                    config,
                    facts,
                    graph,
                    &resolution,
                    graph_files,
                )?);
            }
            bun.as_ref().unwrap_or(&empty)
        } else {
            &empty
        };
        let (roots, root_files) = SharedRoots {
            rule: RULE_ID,
            root: &root,
            roots: options.roots.as_ref(),
            exclude_roots: options.exclude_roots.as_ref(),
            graph,
            vitest,
            graph_files,
            target_roots: &target_roots,
        }
        .with_default_files(&catalog.files)?;
        let policy = config.effective_rule_analysis(application)?.unanalyzable;

        let mut callers = findings::CallerFindings::default();
        let source_index = std::cell::OnceCell::new();
        for (setups, roots, root_files, cuts) in catalog.groups(
            &root,
            vitest,
            graph,
            &resolution,
            graph_files,
            (roots, root_files),
        ) {
            let gap =
                bun::evaluate_group(&cuts, &mut diagnostics, &mut callers, |cuts, callers| {
                    let mut diagnostics = AnalysisDiagnostics::default();
                    let mut scope = trace("test-no-live-repository-scan.reachability", || {
                        reachable::sources(graph, &roots, &root_files, graph_files, &setups, cuts)
                    })?;
                    setups.report_gaps(&scope.files, &mut diagnostics, policy);
                    let filter = path_filter::RulePathFilter::new(&root, config, application)?;
                    let mut active = source_index
                        .get_or_init(|| {
                            trace("test-no-live-repository-scan.source-index", || {
                                sources::Index::new(graph.resolved_call_sites(), |file| {
                                    filter.is_match(file)
                                })
                            })
                        })
                        .active(&scope.sources);
                    for (site, expr) in trace("test-no-live-repository-scan.registry", || {
                        registry::apply(
                            graph,
                            facts,
                            &mut scope,
                            &mut active,
                            &options.enumerators,
                            &resolution,
                            graph_files,
                        )
                    }) {
                        findings::unresolved_findings(&mut diagnostics, options.unresolved_root)
                            .push(findings::unresolved_dispatch(
                                &root,
                                application,
                                site,
                                &expr,
                            ));
                    }
                    scope.links = std::sync::Arc::new(links::Links::collect(graph, &active, facts));
                    let reachable = &scope.sources;
                    let fixture_dirs = options.fixture_dirs();
                    let analyzers =
                        subprocess::Gate::new(&root, application, facts, &options, &fixture_dirs);
                    let mut sites = requires::Sites::default();
                    let owners = std::cell::OnceCell::new();
                    let selected =
                        scope
                            .calls
                            .effective_sites_with_base(graph)
                            .filter_map(|(base, site)| {
                                let include = match base {
                                    Some(index) => active.selected(index),
                                    None => {
                                        reachable.contains(&site_source_node(site))
                                            && filter.is_match(&site.file)
                                    }
                                };
                                (include && site.invocation == InvocationKind::Call).then_some(site)
                            });
                    if !options.runtime_assets.is_empty() {
                        asset_paths.prepare(selected.clone(), facts, &options);
                    }
                    let ctx = evaluate::Evaluation {
                        root: &root,
                        config,
                        application,
                        options: &options,
                        graph,
                        scope: &scope,
                        active: &active,
                        facts,
                        graph_files,
                        resolution: &resolution,
                        setups: &setups,
                        fixture_dirs: &fixture_dirs,
                        policy,
                    };
                    let mut state = evaluate::EvalState {
                        analyzers: &analyzers,
                        asset_paths: &mut asset_paths,
                        sites: &mut sites,
                        owners: &owners,
                        callers,
                        diagnostics: &mut diagnostics,
                    };
                    evaluate::evaluate_sites(&ctx, selected, &mut state);
                    for finding in
                        sites.unresolved_requires(&root, application, facts, &options.enumerators)
                    {
                        findings::unresolved_findings(&mut diagnostics, options.unresolved_root)
                            .push(finding);
                    }
                    if let Some(owners) = owners.get() {
                        owners.report_scan_stats();
                    }
                    Ok((diagnostics, scope.gap))
                })?;
            if gap {
                for file in &root_files {
                    diagnostics.unanalyzable(policy, bun::gap(&root, file, application));
                }
            }
        }
        findings::unresolved_findings(&mut diagnostics, options.unresolved_root)
            .extend(callers.into_findings());
    }
    for list in [&mut diagnostics.findings, &mut diagnostics.advisories] {
        sort_findings(list);
        list.dedup();
    }
    Ok(diagnostics)
}

#[cfg(test)]
mod tests;
