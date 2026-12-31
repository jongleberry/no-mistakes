#[doc(hidden)]
pub fn discover_tests_from_visible_with_sources(
    root: &Path,
    config: &NoMistakesConfig,
    runner: TestRunner,
    visible_paths: &[PathBuf],
    tsconfig: &crate::codebase::ts_resolver::TsConfig,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> Result<DiscoveredTests> {
    let (go_work, go_module_boundaries) = if runner == TestRunner::Go {
        let owned = sources.is_none().then(|| {
            crate::codebase::ts_source::VisiblePathSnapshot::from_paths(root, visible_paths)
                .source_store_for(root)
        });
        let store = sources.or(owned.as_deref()).expect("source store available");
        let gw = go_commands::read_go_work(root, visible_paths, store);
        let boundaries = crate::codebase::lang_frontends::GoModuleBoundaries::new(
            root,
            &config.tests.go.modules,
            visible_paths,
            Some(store),
            gw.as_ref(),
        );
        (gw, Some(boundaries))
    } else {
        (None, None)
    };
    let (projects, swift_facts) = if runner == TestRunner::Swift {
        let (projects, facts) =
            swift_projects::swift_projects_and_facts_from_visible(root, config, visible_paths);
        (projects, Some(facts))
    } else {
        (
            projects::runner_projects_from_visible(root, config, runner, visible_paths, tsconfig)?,
            None,
        )
    };
    let mut discovered = discover_from_projects_from_visible(
        DiscoveryRequest::new(root, config, runner, visible_paths, tsconfig)
            .with_sources(sources)
            .with_swift_facts(swift_facts.as_ref())
            .with_go_module_boundaries(go_module_boundaries.as_ref()),
        projects,
        None,
    )?;
    if runner == TestRunner::Go {
        go_commands::finish(
            &mut discovered,
            root,
            config,
            visible_paths,
            sources,
            go_work.as_ref(),
        );
    }
    Ok(discovered)
}
