fn collect_playwright_route_edges_for_settings(
    root: &Path,
    all_files: &[PathBuf],
    facts: Option<&dyn TsFactLookup>,
    (snapshot, tsconfig, catalog, scope, kit_workspace): (
        &VisiblePathSnapshot,
        &crate::codebase::ts_resolver::TsConfig,
        Option<&crate::codebase::ts_resolver::TsConfigCatalog>,
        PlaywrightGraphScope<'_>,
        &crate::playwright::sveltekit::DetectedSvelteKitWorkspace,
    ),
    settings: &Settings,
    interner: &PathInterner,
) -> PlaywrightRouteEdges {
    let all_file_set: HashSet<PathBuf> = all_files.iter().cloned().collect();
    let frontend_root = RepoPath::resolve_os_path(root, &settings.frontend_root);
    let kit_app = kit_workspace.app_for_frontend_root(&frontend_root);
    let routes = pipeline_routes::shared_playwright_routes_with_kit(
        root,
        settings,
        facts,
        snapshot,
        kit_app.as_ref(),
    );
    let intercepted =
        std::cell::LazyCell::new(|| collect_intercepted_pages(&frontend_root, &all_file_set));
    let kit_layouts = std::cell::LazyCell::new(|| {
        kit_app.as_ref().map(|kit| {
            no_mistakes_playwright::sveltekit::SvelteKitLayoutIndex::build(
                &kit.routes_dir,
                &kit.package_root,
                &kit.config,
                &all_file_set,
            )
        })
    });
    let mut test_edges = Vec::new();
    let mut navigations = Default::default();
    let mut config_edges = Vec::new();
    if !scope.integration_routes_only {
        let route_idx = pipeline_routes::mapped_index_with_kit(
            root,
            settings,
            facts,
            &routes,
            snapshot,
            kit_app.as_ref(),
        );
        if routes.is_empty() && !route_idx.aliases.has_rules() && route_idx.config_warning.is_none()
        {
            return PlaywrightRouteEdges::default();
        }
        if let Ok((test_files, _)) =
            crate::playwright::analysis::pipeline_setup::discover_graph_tests(
                root,
                settings,
                facts,
                snapshot,
                Some((tsconfig, catalog, scope.unresolved)),
            )
        {
            let selector_regexes =
                crate::playwright::selectors::compile_selector_regexes_with_html_ids(
                    &settings.selector_attributes,
                    &settings.component_selector_attributes,
                    settings.html_ids,
                );
            let selector_index = Default::default();
            let test_analysis = crate::playwright::analysis::context::TestAnalysisContext {
                root,
                route_index: &route_idx,
                selector_index: &selector_index,
                navigation_helpers: &settings.navigation_helpers,
                selector_wrappers: &settings.selector_wrappers,
                selector_regexes: &selector_regexes,
                test_policy: crate::codebase::playwright_facts::occurrence::TestPolicy {
                    assert_conditional_tests: false,
                    allow_skipped_tests: false,
                },
            };
            test_edges.extend(playwright_direct_edges::direct_test_edges(
                &test_files,
                facts,
                settings,
                &test_analysis,
            ));
            if let (Some(facts), Some(imports)) = (facts, scope.imports) {
                let specs = playwright_navigations::Navigations {
                    facts,
                    imports,
                    context: &test_analysis,
                    lowering: scope.navigation_lowering,
                    resolve_cache: dashmap::DashMap::new(),
                    lowered_files: std::sync::atomic::AtomicU64::new(0),
                };
                let pages = |pages| {
                    with_layouts(
                        pages,
                        &frontend_root,
                        &all_file_set,
                        &intercepted,
                        kit_app.as_ref().zip(kit_layouts.as_ref()),
                    )
                };
                let reached = specs.collect(&test_files, &routes, pages);
                test_edges.extend(reached.0);
                navigations = reached.1;
                sveltekit_edges::collect_uncertain_suites(&test_files, facts, &mut navigations);
            }
        }
        config_edges = config::dependencies(
            root,
            &route_idx,
            &test_edges,
            &mut navigations,
            (interner, &all_file_set),
        );
    }
    if let Ok(integration) = integration_routes::edges(root, settings, &routes, facts) {
        test_edges.extend(integration);
    }
    let mut edges = sveltekit_edges::finish_route_edges(
        root,
        &frontend_root,
        &all_file_set,
        &intercepted,
        kit_app.as_ref().zip(kit_layouts.as_ref()),
        &test_edges,
        &navigations,
        interner,
    );
    edges.extend(config_edges);
    PlaywrightRouteEdges { edges, navigations }
}
