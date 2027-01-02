fn to_project(
    runner_config: &Path,
    config_dir: &Path,
    root: &Path,
    mapped: Option<&Path>,
    mut options: Options,
    resolver: &dyn ImportResolution,
) -> ConfigProject {
    let cwd = mapped.unwrap_or(root);
    use crate::integration_tests::runner_config::record_storybook_project;
    let config_base = options.config_base.take();
    let config_dir = config_base.as_deref().unwrap_or(config_dir);
    let project_root = options
        .root
        .as_deref()
        .map(|project_root| {
            if project_root.is_absolute() {
                project_root.to_path_buf()
            } else {
                config_dir.join(project_root)
            }
        })
        .unwrap_or_else(|| config_dir.to_path_buf());
    let project_root = crate::codebase::ts_resolver::normalize_path(&project_root);
    let discovery_dir = options
        .discovery_dir
        .take()
        .and_then(Result::ok)
        .flatten()
        .filter(|dir| !dir.as_os_str().is_empty() && !options.hidden_fields)
        .map(|dir| crate::codebase::ts_resolver::normalize_path(&cwd.join(dir)));
    let discovery = discovery_dir.as_deref().unwrap_or(&project_root);
    if let Some(path) = &options.unread_storybook {
        record_storybook_project(runner_config, options.name.as_deref(), true);
        crate::integration_tests::runner_config::record_vitest_pattern_gap(
            path,
            "Storybook stories",
        );
    }
    let mut exclude_mdx = options.storybook.is_some();
    let mut include_base = discovery;
    let mut storybook_aliases = Vec::new();
    if let Some(plugins) = options.storybook.take() {
        // Storybook never collects MDX. When ordinary Vitest globs can also
        // apply, filter the story matches before unioning the two lists so a
        // project-wide exclusion cannot erase an explicit MDX test.
        let mut scoped = discovery_dir
            .as_deref()
            .filter(|dir| *dir != root && resolver.visible_files().is_some());
        if plugins.optional && options.include.is_some() {
            scoped = Some(scoped.unwrap_or(root));
            exclude_mdx = false;
        }
        include_base = scoped.unwrap_or(root);
        let mut stories = Vec::new();
        let mut incomplete = options.unread_storybook.is_some();
        for plugin in plugins.calls {
            let (patterns, gap, aliases) =
                plugin.apply(&mut options, config_dir, cwd, root, scoped, resolver);
            record_storybook_project(runner_config, options.name.as_deref(), gap);
            stories.extend(patterns);
            storybook_aliases.extend(aliases);
            incomplete |= gap;
        }
        // A branch without the addon uses Vitest discovery, relative to test.dir.
        if plugins.optional || (incomplete && options.include.is_some()) {
            let include = options.include.take().unwrap_or_else(default_include);
            stories.extend(patterns::prefix_globs(include_base, discovery, &include));
        }
        options.include = Some(stories);
    }
    let unproven_include = options.unproven_include();
    // Patterns read from Storybook main start at include_base. The runner defaults
    // and includeSource matches start at the discovery directory.
    let read_include = options.include.clone().unwrap_or_default();
    let mut any_folder = options.any_folder();
    let known_scope = !options.misses_tests() && !options.can_hide_root();
    let defaults = options.include.is_none() && unproven_include.is_empty();
    let mut include = options.include.unwrap_or_else(default_include);
    if options.proven_only || options.unread_exclude {
        include.retain(|pattern| !unproven_include.contains(pattern));
    }
    let mut modules = modules::dependencies(options.modules);
    if known_scope && discovery != project_root {
        any_folder.displaced_defaults =
            patterns::prefix_globs(root, &project_root, &default_include());
    }
    let is_workers_pool = options.workers_pool == Some(true);
    let mut workers_pool = options
        .workers_pool_inputs
        .map(|inputs| inputs.into_dependencies(is_workers_pool));
    let mut workers_plugins = options
        .workers_plugin_inputs
        .map(|inputs| inputs.into_dependencies(is_workers_pool));
    resolve_setup_dependencies(
        options
            .setup_files
            .iter_mut()
            .chain(options.global_setup.iter_mut())
            .chain(workers_pool.iter_mut())
            .chain(workers_plugins.iter_mut())
            .flatten()
            .chain(&mut modules),
        &project_root,
        root,
        resolver,
    );
    if let Some(setups) = options.setup_files.as_mut() {
        merge_setups::dedupe_resolved_setups(setups);
    }
    if let Some(setups) = options.global_setup.as_mut() {
        merge_setups::dedupe_resolved_setups(setups);
    }
    if let Some(setups) = workers_pool.as_mut() {
        merge_setups::dedupe_resolved_setups(setups);
    }
    if let Some(setups) = workers_plugins.as_mut() {
        merge_setups::dedupe_resolved_setups(setups);
    }
    // An explicit test.exclude replaces the runner defaults, even when empty.
    let mut exclude = options
        .exclude
        .unwrap_or_else(|| defaults::exclude(config_dir));
    if exclude_mdx {
        // The addon excludes documentation even when main lists it alongside CSF.
        exclude.push("**/*.mdx".to_owned());
    }
    let source_matches =
        patterns::include_source(&options.suites.in_source, &exclude, discovery, resolver);
    options.conditions.unknown |= options.hidden_fields || options.unresolved_entry;
    let alias_cwd_root = cwd_root_for_aliases(
        runner_config,
        config_dir,
        root,
        mapped,
        options.standalone_config,
    );
    let (resolved_aliases, runtime_aliases, unread_vitest_aliases) =
        options::combined_vitest_aliases(options.test_aliases, options.aliases)
            .materialize(alias_cwd_root.as_deref());
    let suite_include: Vec<String> = include.iter().chain(&source_matches).cloned().collect();
    let additional_suites =
        options
            .suites
            .patterns(root, discovery, defaults.then_some(&suite_include));
    ConfigProject {
        config: None,
        run_config: options.standalone_config_path.map(|path| {
            no_mistakes_testing_engine::vitest_project_merge::RunConfig::AlsoReads(
                relative_slash_path(root, &path),
            )
        }),
        workspace: false,
        policy_name: options.name.clone(),
        runner_project_arg: options.name,
        scope: Some(relative_slash_path(root, &project_root)),
        include: patterns::prefix_globs(root, include_base, &include)
            .into_iter()
            .chain(patterns::prefix_globs(root, discovery, &source_matches))
            .collect(),
        exclude: patterns::prefix_globs(root, discovery, &exclude),
        jest: None,
        directory_fallback: None,
        declared_deadlines: options.deadlines,
        unproven_include: {
            let (read, defaults): (Vec<_>, Vec<_>) = unproven_include
                .into_iter()
                .partition(|pattern| read_include.contains(pattern));
            patterns::prefix_globs(root, include_base, &read)
                .into_iter()
                .chain(patterns::prefix_globs(root, discovery, &defaults))
                .collect()
        },
        any_folder,
        matcher_warnings: Vec::new(),
        module_name_mapper: storybook_aliases
            .into_iter()
            .chain(mappings::for_entries(&resolved_aliases, &project_root))
            .collect(),
        vitest_conditions: options.conditions,
        jest_environment: Default::default(),
        runtime_aliases,
        unread_vitest_aliases,
        additional_suites,
        vitest_concurrent: options.concurrent.unwrap_or(false),
        playwright_storage_state: None,
        playwright_patterns: None,
        playwright_dependencies: Vec::new(),
        playwright_name_unresolved: false,
        vitest_setup: options
            .setup_files
            .into_iter()
            .flatten()
            .chain(options.global_setup.into_iter().flatten())
            .chain(workers_pool.into_iter().flatten())
            .chain(workers_plugins.into_iter().flatten())
            .chain(modules)
            .collect(),
    }
}
