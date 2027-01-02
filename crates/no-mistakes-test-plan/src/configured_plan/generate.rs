pub fn generate_configured_plan_with_prepared(
    inputs: ConfiguredPlanInputs<'_>,
    cargo_view: &mut Option<CargoPlanView>,
) -> Result<TestPlan> {
    let ConfiguredPlanInputs {
        args, framework, root, config, changed_files, deleted_files, diff_files,
        lockfile_changed_packages, workspace_map, forced_fallback, discovered_tests,
        prepared, mut timing,
    } = inputs;
    *cargo_view = (framework == TestFramework::Cargo).then(|| {
        let (graph, _) = graph::prepared_graph(prepared, timing.as_deref_mut())?;
        cargo_plan_targets::build_cargo_plan_view(args, prepared, graph, discovered_tests, changed_files)
    }).transpose()?;
    let cargo_deleted = cargo_view.as_ref().map(|_| cargo_plan::deleted::cargo_deleted_files(&prepared.collected, changed_files, root));
    let deleted_files = cargo_deleted.as_deref().unwrap_or(deleted_files);
    let early_outcome = no_mistakes_core::perf_trace::trace("tests_plan.fallback", || -> Result<_> {
        let env = configured_environment(args, framework, config)?;
        // A possible Cargo host must not suppress a configured trigger for source edits.
        let fallback_tests = cargo_view.as_ref().map_or(discovered_tests, |view| &view.unfiltered_discovered);
        let all_tests = &fallback_tests.tests;
        // Cargo projects inline tests and removes helper modules after path discovery.
        prepared.output.discover(cargo_view.as_ref().map_or(all_tests.len(), CargoPlanView::scoped_test_file_count));
        let vitest_setup_warnings = vitest_setup_fallback::framework_warnings(
            framework, root, prepared.setup_projects(framework),
        );
        let all_test_set: HashSet<PathBuf> = discovered_tests.tests.iter().cloned().collect();
        let effective_limit = override_limit(env.limit.as_ref(), args);
        let has_global_limit = effective_limit.is_some();
        let dependency_triggers = dependency_triggers(
            root, config, framework, changed_files, &all_test_set, prepared,
        )?;
        let global_config_fallback = effective_global_config_fallback(&env, args);
        let request = early_fallback_request(EarlyFallbackInputs {
            args, framework, env: &env, global_config_fallback, changed_files,
            forced_fallback: forced_fallback.as_ref(),
            dependency_fallback: dependency_triggers.fallback.as_ref(),
            limit: limit_count(effective_limit.as_ref(), all_tests.len()).unwrap_or(all_tests.len()),
            has_limit: has_global_limit,
        });
        let all_plan = request.map(|request| {
            let mut plan = fallback_plan(root, all_tests, request);
            plan.warnings.extend(vitest_setup_warnings.iter().cloned());
            plan.warnings.extend(dependency_triggers.warnings.iter().cloned());
            attach_targets(&mut plan, root, fallback_tests);
            plan.warnings.extend(prepared.tsconfig_warnings(Some(framework)));
            plan
        });
        Ok((env, effective_limit, vitest_setup_warnings, all_test_set, has_global_limit,
            dependency_triggers, global_config_fallback, all_plan))
    })?;
    let (env, effective_limit, vitest_setup_warnings, all_test_set, has_global_limit,
        dependency_triggers, global_config_fallback, all_plan) = early_outcome;
    if deleted_files.is_empty() || !native_fallback_lang::is_native_framework(framework) {
        if let Some(mut plan) = all_plan {
            cargo_docs::append(prepared, cargo_view.as_ref(), changed_files, &mut plan, true)?;
            return Ok(plan);
        }
    }
    let (graph, json_assets) = graph::prepared_graph(prepared, timing)?;
    let roots = project_entry::roots(prepared, graph, framework, discovered_tests, changed_files);
    let discovered_tests = cargo_view.as_ref()
        .map_or(discovered_tests, |view| &view.filtered_discovered);
    let all_tests = discovered_tests.tests.clone();
    let global_limit = limit_count(effective_limit.as_ref(), all_tests.len()).unwrap_or(all_tests.len());
    let all_test_set = cargo_view.as_ref()
        .map_or(all_test_set, |view| view.candidate_test_set.clone());
        let (native_dependency_candidates, native_semantic_seeds, lockfile_seed_result, vitest_setup_fallback, selection) = no_mistakes_core::perf_trace::trace("tests_plan.select", || -> Result<_> {
        let changed_files = roots.as_ref();
        let test_filter = prepared.test_filter().clone();
        let coverage_hints = build_coverage_hints_from_prepared(prepared, config, framework, diff_files, &all_tests, graph);
        let json_assets = crate::prepared_plan::javascript_dependency_framework(Some(framework))
            .then_some(json_assets);
        let mut warnings: Vec<Warning> = prepared.tsconfig_warnings(Some(framework));
        warnings.extend(manual_warnings::collect(framework, graph, root, changed_files, &all_test_set));
        if let Some(view) = cargo_view.as_ref() {
            use cargo_plan_targets::gates;
            warnings.extend(view.disabled_changes.iter().map(|file| gates::warning(view, file)));
        }
        warnings.extend(json_assets.into_iter().flat_map(|assets| assets.warnings.iter().cloned()));
        if framework == TestFramework::Playwright {
            warnings.extend(playwright_coverage_warnings::for_plan(
                root, config, graph, changed_files, discovered_tests, &test_filter, prepared.server_route_closures(),
            )?);
        }
        let mut warnings_seen: HashSet<WarningKey> = warnings.iter().map(warning_key).collect();
        for changed in changed_files {
            push_resource_diagnostics_for_framework(graph, root, changed, Some(framework), &mut warnings, &mut warnings_seen);
        }
        if crate::prepared_plan::javascript_dependency_framework(Some(framework)) {
            let removed = crate::plan::import_deletions(prepared);
            crate::plan::angular::push_deleted_angular_warnings(graph, root, &removed, &mut warnings, &mut warnings_seen);
        }
        warnings.extend(vitest_setup_warnings.into_iter().chain(dependency_triggers.warnings));
        let warnings_seen: HashSet<WarningKey> = warnings.iter().map(warning_key).collect();
        let dotnet = prepared.dotnet_facts().map(|facts| (facts, discovered_tests));
        let native_dependency_candidates = native_dependency_candidates(
            framework,
            CandidateContext {
                dotnet, vitest_mocks: None, reason_limit: usize::MAX,
                root, changed_files, graph, all_tests: &all_tests, support: &discovered_tests.support, all_test_set: &all_test_set,
                test_filter: &test_filter, used: &HashSet::new(), hints: &coverage_hints,
            },
        );
        let mut groups = configured_groups(&env, framework);
        let reason_limit = if has_global_limit { usize::MAX } else { prepared.output.limit() };
        let lockfile_seed_result = (!lockfile_changed_packages.is_empty()).then(|| {
            lockfile_seed_candidates(
                lockfile_changed_packages, workspace_map, graph, prepared, &all_test_set,
                (framework == TestFramework::Playwright).then_some(discovered_tests),
                if groups.iter().any(|g| g.type_ == no_mistakes_core::config::v2::schema::TestPlanGroupType::Dependencies && g.limit.is_none()) { reason_limit } else { usize::MAX },
            )
        });
        let native_semantic_seeds = native_semantic_seed_candidates(root, prepared, graph, &all_test_set, Some(framework));
        let mut targeted_candidates = targeted_dependency_candidates(root, &all_tests, discovered_tests, &dependency_triggers.targeted, &dependency_triggers.targeted_tests);
        targeted_candidates.extend(runner_config::with_graph(framework, root, changed_files, discovered_tests, Some((graph, prepared))));
        targeted_candidates.extend(jest_mapper::candidates(framework, prepared, graph, discovered_tests, &all_test_set, changed_files));
        let (deleted, possible) = crate::plan::configured_deleted_imports(
            prepared, framework, &all_test_set, discovered_tests, &mut targeted_candidates,
        )?;
        let mut continuations = Default::default();
        if framework == TestFramework::Playwright {
            let removed = crate::plan::import_deletions(prepared);
            let (projects, confirmed) = crate::configured_plan::setup_projects::candidates(
                root, graph, discovered_tests,
                changed_files.iter().map(|file| (file, false)).chain(removed.iter().map(|file| (file, true))),
                &all_test_set, deleted.iter().chain(&possible),
            );
            continuations = confirmed;
            targeted_candidates.extend(projects);
            targeted_candidates.extend(no_mistakes_core::playwright::navigation_warnings::limited_candidates(root, graph, discovered_tests));
            let files = changed_files.iter().chain(&removed);
            targeted_candidates.extend(files.clone().flat_map(|file|
                crate::setup_candidates::candidates(root, graph, file, Some(discovered_tests), None)));
            targeted_candidates.extend(storage_state::candidates(root, graph, discovered_tests, files));
        }
        let has_semantic_dependency_candidates = !targeted_candidates.is_empty()
            || lockfile_seed_result
                .as_ref()
                .is_some_and(|result| !result.candidates.is_empty())
            || !native_semantic_seeds.candidates.is_empty();
        let target_only_group_index = insert_synthesized_dependency_group(&mut groups, has_semantic_dependency_candidates);
        let mut vitest_setup_fallback = VitestSetupFallback::new(VitestSetupFallbackInputs {
            framework, root, changed_files, deleted_files, projects: prepared.setup_projects(framework),
            discovered: discovered_tests, has_global_limit, all_test_count: all_tests.len(),
        });
        let selection_changes = graph::selection_changes(prepared, graph, framework, changed_files);
        let vitest_mocks = crate::configured_plan_candidates::vitest_mocks::VitestMockFilter::for_plan(framework, root, graph, discovered_tests, &selection_changes, deleted_files, prepared.setup_projects(framework).unwrap_or(&[]));
        let mut selection = select_configured_groups(GroupSelectionInputs {
            dotnet, vitest_mocks: vitest_mocks.as_ref(), reason_limit: prepared.output.limit(),
            framework, root, changed_files: &selection_changes, graph, all_tests: &all_tests,
            support: &discovered_tests.support, all_test_set: &all_test_set, test_filter: &test_filter,
            coverage_hints: &coverage_hints, groups: &groups, target_only_group_index,
            targeted_candidates: &targeted_candidates, deleted: &deleted,
            lockfile_seed_result: lockfile_seed_result.as_ref(),
            native_semantic_candidates: &native_semantic_seeds.candidates,
            has_global_limit, remaining_global: if framework == TestFramework::Playwright {
                let seeds = lockfile_seed_result.iter().flat_map(|result| &result.candidates);
                crate::setup_candidates::budget(root, discovered_tests, targeted_candidates.iter().chain(seeds), global_limit, has_global_limit)
            } else { global_limit }, warnings, warnings_seen,
            vitest_setup_fallback: &mut vitest_setup_fallback,
        })?;
        if framework == TestFramework::Playwright {
            crate::configured_plan::project_traversal::restore_targets(root, discovered_tests, &targeted_candidates, continuations, &mut selection.selected_map);
        }
        Ok((
            native_dependency_candidates, native_semantic_seeds, lockfile_seed_result,
            vitest_setup_fallback, selection,
        ))
    })?;
    let mut owners = dotnet_owners::Owners::default();
    if framework == TestFramework::Dotnet {
        owners.direct.extend(changed_files.iter().map(|path| relative_path(root, path)));
    }
    let mut plan = finish_configured_plan(FinalizeInputs {
        owners: &mut owners, warning_files: args.warning_files(), framework, root, config, changed_files, deleted_files, discovered_tests, graph,
        prepared, cargo_view: cargo_view.as_ref(),
        native_dependency_candidates, native_semantic_seeds, dotnet_facts: prepared.dotnet_facts(),
        global_config_fallback, global_limit, has_global_limit,
        lockfile_seed_result, vitest_setup_fallback, selection,
    })?;
    if let Some(mut all) = all_plan {
        all.warnings.extend(plan.warnings.into_iter().filter(|w| w.r#type == no_mistakes_core::tests::plan_config::UNTRACED_DELETED_FILE_WARNING));
        cargo_docs::append(prepared, cargo_view.as_ref(), changed_files, &mut all, true)?;
        return Ok(all);
    }
    cargo_docs::append(prepared, cargo_view.as_ref(), changed_files, &mut plan, false)?;
    if framework == TestFramework::Playwright {
        plan.warnings.extend(no_mistakes_core::playwright::navigation_warnings::for_selection(root, graph, changed_files, discovered_tests, &plan.selected_tests));
        plan.warnings = sorted_warnings(plan.warnings);
    }
    if framework == TestFramework::Dotnet {
        if let Some(facts) = prepared.dotnet_facts() {
            dotnet_owners::narrow_linked_targets(root, facts, &owners, &mut plan.selected_tests);
        }
    }
    Ok(plan)
}
