use crate::check_tasks::{
    run_codebase_check_with_catalog, run_filesystem_rules_check_with_facts, run_integration_check,
    run_queue_check, run_rules_check, CodebaseCheckInputs,
};
mod catalog;
pub use catalog::{catalog_checks_requested, run_domain_checks_with_catalogs};
mod inputs;
mod react_dispatch;
mod rust_live_scan;
pub use inputs::{DomainCheckInputs, DomainResults};

fn run_selected_domains(inputs: DomainCheckInputs<'_>, audit_queues: bool) -> DomainResults {
    let observer = no_mistakes::diagnostics::current();
    let manifests = inputs.manifest_catalog();
    let i = &inputs;
    use no_mistakes::codebase::rules::nextjs_redirect_destinations::PreparedConfigResolver;
    let next_config_resolver = PreparedConfigResolver::for_request(
        manifests.as_ref(),
        i.prepared_tsconfig_catalog,
        i.discovered_files,
        &i.session,
        i.config,
        || i.manifest_inputs(),
    );
    let (fs_config, defer_rust_live_scan) =
        rust_live_scan::split_config(i.config, i.filesystem_rules_enabled, &i.sources);

    let ((react, queues), (mut rules, (integration, (codebase, filesystem_rules)))) = rayon::join(
        || {
            rayon::join(
                || {
                    no_mistakes::diagnostics::with_observer(observer.clone(), || {
                        react_dispatch::run(react_dispatch::Inputs {
                            session: &i.session,
                            root: i.root,
                            enabled: i.react_enabled,
                            facts: i.facts,
                            prepared: i.prepared_react,
                            sources: i.sources.as_ref(),
                            defer_suppression: i.defer_suppression,
                            catalog: i.prepared_tsconfig_catalog,
                            visible_paths: i.visible_paths,
                        })
                    })
                },
                || {
                    no_mistakes::diagnostics::with_observer(observer.clone(), || {
                        run_queue_check(
                            i.root,
                            i.prepared_tsconfig_catalog,
                            i.queues_enabled,
                            i.config,
                            i.facts,
                            &i.session,
                            i.sources.as_ref(),
                        )
                    })
                },
            )
        },
        || {
            rayon::join(
                || {
                    no_mistakes::diagnostics::with_observer(observer.clone(), || {
                        run_rules_check(
                            no_mistakes::codebase::rules::PreparedRulesCheck {
                                session: i.session.clone(),
                                root: i.root,
                                config_path: i.config_path.as_deref(),
                                tsconfig_path: i.tsconfig_path.as_deref(),
                                shared: i.facts,
                                prepared_playwright: i.prepared_playwright,
                                config: i.config,
                                prepared_graph: i.prepared_graph,
                                prepared_tsconfig: i.prepared_tsconfig,
                                prepared_tsconfig_catalog: i.prepared_tsconfig_catalog,
                                prepared_vitest_projects: i.vitest_projects,
                                prepared_playwright_projects: i.playwright_projects,
                                inferred_roots: Some(i.inferred_roots),
                                sources: Some(i.sources.as_ref()),
                            },
                            i.dependency_graph.as_deref(),
                            i.sources.as_ref(),
                            i.defer_suppression,
                        )
                    })
                },
                || {
                    rayon::join(
                        || {
                            no_mistakes::diagnostics::with_observer(observer.clone(), || {
                                run_integration_check(
                                    &i.session,
                                    i.root,
                                    i.integration_enabled,
                                    i.config,
                                    i.facts,
                                    i.prepared_tsconfig_catalog,
                                    i.visible_paths,
                                )
                            })
                        },
                        || {
                            rayon::join(
                                || {
                                    no_mistakes::diagnostics::with_observer(
                                        observer.clone(),
                                        || {
                                            run_codebase_check_with_catalog(CodebaseCheckInputs {
                                                session: &i.session,
                                                root: i.root,
                                                config: i.codebase_config,
                                                prepared_tsconfig_catalog: i
                                                    .prepared_tsconfig_catalog,
                                                enabled: i.unique_exports_enabled,
                                                facts: i.facts,
                                                inferred_roots: i.inferred_roots,
                                                defer_suppression: i.defer_suppression,
                                            })
                                        },
                                    )
                                },
                                || {
                                    no_mistakes::diagnostics::with_observer(
                                        observer.clone(),
                                        || {
                                            run_filesystem_rules_check_with_facts(
                                                i.root,
                                                fs_config.as_ref(),
                                                i.filesystem_rules_enabled,
                                                i.discovered_files,
                                                no_mistakes::codebase::rules::filesystem_dispatch::PreparedFilesystemRuleInputs { dependency_graph: i.dependency_graph.as_deref(),
                                                    session: Some(&i.session),
                                                    snapshot: i.visible_paths,
                                                    next_config_resolver: next_config_resolver.as_ref(),
                                                    sources: std::sync::Arc::clone(&i.sources),
                                                    vitest_catalog: i.vitest_projects,
                                                    workflow_documents: i.workflow_documents,
                                                    tsconfig_gate_project_inputs: i.tsconfig_gate_project_inputs,
                                                    config_path: i.config_path.as_deref(),
                                                },
                                                Some(i.facts),
                                                i.defer_suppression,
                                            )
                                        },
                                    )
                                },
                            )
                        },
                    )
                },
            )
        },
    );
    let filesystem_rules = if defer_rust_live_scan {
        rust_live_scan::append_deferred(filesystem_rules, i)
    } else {
        filesystem_rules
    };
    let queues = queues.map(|(task, audit)| {
        if audit_queues && i.session.check_failures().is_empty() {
            if let Ok(output) = &mut rules {
                let audit = audit.complete(i.config);
                output
                    .suppression_sources
                    .extend(std::iter::repeat_n(None, audit.len()));
                output.findings.extend(audit);
            }
        }
        task
    });
    (
        react,
        queues,
        rules,
        integration,
        codebase,
        filesystem_rules,
    )
}
