use super::{
    assets, bun, config, evaluate, findings, groups, links, path_filter, reachable, registry,
    requires, site_source_node, sources, subprocess, target_roots, trace, AnalysisDiagnostics,
    InvocationKind, LiveScanGraphRequest, Options, Resolution, Result, SharedRoots, RULE_ID,
};

pub(super) fn collect(request: LiveScanGraphRequest<'_>) -> Result<AnalysisDiagnostics> {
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
    let asset_paths = assets::AssetPaths::new(&root);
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
        let source_index = std::sync::OnceLock::new();
        let registry_candidates = std::sync::OnceLock::new();
        let registry_scan_index = std::sync::OnceLock::new();
        let groups = catalog.groups(
            &root,
            vitest,
            graph,
            &resolution,
            graph_files,
            (roots, root_files),
        );
        let results = groups::scan(&groups, |(setups, roots, root_files, cuts)| {
            let mut diagnostics = AnalysisDiagnostics::default();
            let mut callers = findings::CallerFindings::default();
            let gap =
                bun::evaluate_group(cuts, &mut diagnostics, &mut callers, |cuts, callers| {
                    let mut diagnostics = AnalysisDiagnostics::default();
                    let mut scope = trace("test-no-live-repository-scan.reachability", || {
                        reachable::sources(graph, roots, root_files, graph_files, setups, cuts)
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
                            &registry_candidates,
                            &registry_scan_index,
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
                        setups,
                        fixture_dirs: &fixture_dirs,
                        policy,
                    };
                    let mut state = evaluate::EvalState {
                        analyzers: &analyzers,
                        asset_paths: &asset_paths,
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
                for file in root_files {
                    diagnostics.unanalyzable(policy, bun::gap(&root, file, application));
                }
            }
            Ok((diagnostics, callers))
        })?;
        let mut callers = findings::CallerFindings::default();
        for (group, evidence) in results {
            diagnostics.append(group);
            callers.merge(evidence);
        }
        findings::unresolved_findings(&mut diagnostics, options.unresolved_root)
            .extend(callers.into_findings());
    }
    Ok(diagnostics)
}
