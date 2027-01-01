struct FinalizeInputs<'a> {
    warning_files: no_mistakes_core::tests::WarningFiles,
    owners: &'a mut dotnet_owners::Owners,
    framework: TestFramework,
    root: &'a Path,
    config: &'a NoMistakesConfig,
    changed_files: &'a [PathBuf],
    deleted_files: &'a [PathBuf],
    discovered_tests: &'a DiscoveredTests,
    graph: &'a no_mistakes_core::codebase::dependencies::graph::DepGraph,
    prepared: &'a crate::prepared_plan::PreparedTestPlanRequest,
    cargo_view: Option<&'a cargo_plan_targets::CargoPlanView>,
    native_dependency_candidates: Vec<SelectedTest>,
    native_semantic_seeds: native_semantic_seeds::NativeSemanticSeedResult,
    dotnet_facts: Option<&'a no_mistakes_core::codebase::dotnet::DotnetFactMap>,
    global_config_fallback: bool,
    global_limit: usize,
    has_global_limit: bool,
    lockfile_seed_result: Option<lockfile_seeds::LockfileSeedResult>,
    vitest_setup_fallback: VitestSetupFallback<'a>,
    selection: group_selection_types::GroupSelectionResult,
}

fn finish_configured_plan(inputs: FinalizeInputs<'_>) -> Result<TestPlan> {
    use crate::plan::warnings::resource_warnings::finish_configured;
    let FinalizeInputs {
        owners, warning_files, framework, root, config, changed_files, deleted_files, discovered_tests,
        graph, prepared, cargo_view, native_dependency_candidates, native_semantic_seeds,
        dotnet_facts, global_config_fallback, global_limit, has_global_limit,
        lockfile_seed_result, mut vitest_setup_fallback, selection,
    } = inputs;
    let all_tests = &discovered_tests.tests;
    let mut selected_map = selection.selected_map;
    let mut used = selection.used;
    let mut group_results = selection.group_results;
    let remaining_global = selection.remaining_global;
    let mut warnings = selection.warnings;
    let mut warnings_seen = selection.warnings_seen;
    let mut fallback_reasons = selection.fallback_reasons;
    let lockfile_seeds_injected = selection.lockfile_seeds_injected;
    let fallback_plan_early = no_mistakes_core::perf_trace::trace("tests_plan.fallback", || -> Result<_> {
        native_semantic_seeds.extend_warnings(&mut warnings, &mut warnings_seen);
        if let Some(plan) = native_semantic_fallback_plan(NativeSemanticFallbackInputs {
            root, all_tests, seeds: &native_semantic_seeds, enabled: global_config_fallback,
            limit: global_limit, has_limit: has_global_limit, warnings: &warnings, discovered_tests,
        }) {
            return Ok(Ok(plan));
        }
        if let Some(seed_result) = lockfile_seed_result {
            let seed_warnings = seed_result.untraceable_dependencies.iter().map(|dep| {
                if dep.unreached_files.is_empty() {
                    untraceable_package_dependency_warning(&dep.lockfile, &dep.package_name)
                } else {
                    lockfile_seeds::native_unreached::untraceable_package_importer_warning(
                        &dep.lockfile, &dep.package_name, &dep.unreached_files, warning_files,
                    )
                }
            });
            push_unique_warnings(&mut warnings, seed_warnings);
            let fallback = if lockfile_seeds_injected {
                if let Some(dependency) = global_config_fallback.then(|| {
                    seed_result.untraceable_dependencies.iter().find(|dep| {
                        no_mistakes_core::tests::lockfile_changes::native_framework(&dep.lockfile).is_none()
                    })
                }).flatten() {
                    let changed_file = no_mistakes_core::config::resolve(root, Path::new(&dependency.lockfile));
                    let msg = format!(
                        "`{}` changed transitive dependency `{}`; falling back to full test suite",
                        dependency.lockfile, dependency.package_name,
                    );
                    let mut plan = fallback_plan(
                        root, all_tests,
                        FallbackRequest {
                            group_type: "dependencies", via: "transitive dependency",
                            changed_file: Some(&changed_file), limit: global_limit,
                            has_limit: has_global_limit, reason: msg,
                        },
                    );
                    attach_targets(&mut plan, root, discovered_tests);
                    Some(plan)
                } else {
                    None
                }
            } else {
                apply_lockfile_seeds(
                    seed_result,
                    LockfileSeedApplication {
                        root, global_config_fallback, all_tests, global_limit,
                        has_global_limit, discovered_tests,
                    },
                    LockfileSeedSelection {
                        selected_map: &mut selected_map,
                        used: &mut used,
                        group_results: &mut group_results,
                    },
                )?
            };
            if let Some(mut fallback) = fallback {
                warnings.extend(vitest_setup_fallback.into_lockfile_diagnostics(&used));
                fallback.warnings.extend(warnings);
                let ctx = (root, graph, changed_files, &all_tests[..]);
                finish_configured(framework, warning_files, ctx, &selected_map, &mut fallback.warnings);
                return Ok(Ok(fallback));
            }
        }
        if let Some(view) = cargo_view {
            let cargo = cargo_fallback_selection(CargoFallbackInputs {
                root,
                runner: config.tests.rust.runner,
                graph,
                view,
                changed_files,
                deleted_files,
                selected_map: &mut selected_map,
                dependencies: native_dependency_candidates,
                links: prepared.source_store().plan_links.get().map(std::sync::Arc::as_ref),
            });
            push_unique_warnings(&mut warnings, cargo.warnings);
            if let Some(fallback) = cargo.plan {
                append_native_fallback_picks(
                    root, all_tests, has_global_limit.then_some(remaining_global),
                    fallback.candidates, &mut used, &mut selected_map, &mut group_results,
                );
                let facts = graph.rust_test_facts();
                cargo_upgrade_fallback_targets(root, facts, view,
                    fallback.affected_packages.as_ref(), &mut selected_map);
                cargo_docs::append_fallback(root, facts, view, fallback.affected_packages.as_ref(),
                    changed_files.first().or(deleted_files.first()), &mut selected_map);
                fallback_reasons.push(fallback.reason);
            }
        } else if !all_tests.is_empty() || !deleted_files.is_empty() {
            let mut native_traceable_changed_files: HashSet<_> = native_dependency_candidates.into_iter()
                .flat_map(|test| test.reasons.into_iter().map(|reason| reason.changed_file))
                .collect();
            if framework == TestFramework::Python {
                native_traceable_changed_files.extend(prepared.shadowed_python_aliases());
            }
            let native = native_fallback_selection(NativeFallbackSelectionInputs {
                owners, warning_files,
                scope: NativeFallbackScope {
                    framework, root, config, all_tests, discovered: discovered_tests,
                    dotnet_facts,
                    allow_full_suite_fallback: global_config_fallback,
                    unknown_users: (framework == TestFramework::Python)
                        .then_some(UnknownUsers { graph, sources: prepared.source_store() }),
                    graph: Some(graph),
                    sources: prepared.source_store(), go_module_boundaries: prepared.go_module_boundaries(),
                    revisions: Some(&prepared.revisions), diff_files: &prepared.collected.diff_files,
                    links: prepared.source_store().plan_links.get().map(std::sync::Arc::as_ref),
                },
                changed_files, deleted_files, selected_map: &selected_map,
                extra_traced_changed_files: &native_traceable_changed_files,
                used: &used,
            });
            push_unique_warnings(&mut warnings, native.warnings);
            if let Some((reason, candidates)) = native.fallback {
                append_native_fallback_picks(
                    root, all_tests, has_global_limit.then_some(remaining_global), candidates,
                    &mut used, &mut selected_map, &mut group_results,
                );
                fallback_reasons.push(reason);
            }
        }
        if !vitest_setup_fallback.checked_dependency_group() {
            let remaining = global_limit.saturating_sub(used.len());
            vitest_setup_fallback.apply_without_dependency_group(VitestSetupSelection {
                counted: &HashSet::new(), used: &mut used, selected_map: &mut selected_map,
                group_results: &mut group_results, fallback_reasons: &mut fallback_reasons,
            }, remaining);
        }
        if framework == TestFramework::Vitest {
            let alias = vitest_alias_fallback::selection(
                root, changed_files, deleted_files, prepared.setup_projects(framework), discovered_tests, Some(prepared.test_filter()), selected_map.values(),
            );
            if let Some(fallback) = alias {
                let limit = has_global_limit.then(|| global_limit.saturating_sub(used.len()));
                vitest_alias_fallback::apply_configured(root, all_tests, limit, fallback, vitest_alias_fallback::ConfiguredSelection { used: &mut used, selected_map: &mut selected_map, group_results: &mut group_results, fallback_reasons: &mut fallback_reasons });
            }
        }
        Ok(Err((selected_map, group_results, warnings, fallback_reasons, vitest_setup_fallback.diagnostics)))
    })?;
    let (selected_map, group_results, mut warnings, fallback_reasons, extra_diagnostics) = match fallback_plan_early {
        Ok(plan) => return Ok(plan),
        Err(state) => state,
    };
    Ok(no_mistakes_core::perf_trace::trace("tests_plan.assemble", || {
        warnings.extend(extra_diagnostics);
        finish_configured(framework, warning_files, (root, graph, changed_files, all_tests), &selected_map, &mut warnings);
        let mut plan = TestPlan {
            changed_files: Vec::new(), selected_tests: sorted_selected_tests(selected_map),
            groups: group_results,
            warnings,
            fallback_triggered: !fallback_reasons.is_empty(),
            fallback_reason: (!fallback_reasons.is_empty()).then(|| fallback_reasons.join("; ")),
            ..Default::default()
        };
        attach_targets(&mut plan, root, discovered_tests);
        plan
    }))
}
