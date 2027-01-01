include!("call_pass.rs");

fn collect_call_edges_for_core(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    callable_export_resolutions: &mut CallableExportResolutions,
    module_files: &mut FxHashMap<String, FxHashSet<std::path::PathBuf>>,
    imports: &mut ImportTargetMap,
) -> CallPass {
    use rayon::prelude::*;
    let plan = edge_inputs.plan;
    let module_lookup = plan.effect_selectors || plan.call_module_lookup;
    let indexes = CallableResolutionIndexes {
        external_namespaces: plan.assertion_owners,
        ..Default::default()
    };
    let source_files = edge_inputs.graph_files.import_sources(Some(facts));
    // Resolving a namespace member is part of `calls` as much as of `extends`:
    // a graph built for calls alone still needs `new Errors.X()` to be an edge.
    let namespaces_in_repo = (plan.calls || plan.extends)
        && source_files.iter().any(|path| {
            facts
                .get_ts_facts(path)
                .is_some_and(|file| !file.namespaces.roots.is_empty())
        });
    let per_file = source_files
        .par_iter()
        .filter_map(|path| {
            let file = facts.get_ts_facts(path)?;
            let index = indexes.file(facts, path)?;
            let resolution = CallSiteResolution {
                edge_inputs,
                facts,
                resolver,
                indexes: &indexes,
                path,
                interned_file: edge_inputs.interner.intern_path(path),
                index: &index,
                namespaces_in_repo,
                escapes: Default::default(),
                opaque_external_members: Default::default(),
                call_prerequisites: Default::default(),
            };
            let mut output = CallPass::default();
            if plan.calls && module_lookup {
                output.modules = project_call_module_files(edge_inputs, resolver, path, file);
                if plan.call_module_lookup && !output.modules.is_empty() {
                    output.call_execution.entry(edge_inputs.interner.intern_path(path)).or_default().modules = output
                        .modules
                        .iter()
                        .map(|(spec, target)| (edge_inputs.interner.intern_str(spec), edge_inputs.interner.intern_path(target)))
                        .collect();
                }
            }
            if plan.calls {
                if let Some(replacements) = file.value_flow.replacements.as_ref().filter(|f| f.requires_receiver_proof()) {
                    output.replacement_files.push((path.clone(), std::sync::Arc::clone(replacements)));
                }
                value_flow::collect_constructors(&resolution, file, &mut output);
                if !file.abstract_classes.is_empty() && !file.per_item_calls.is_empty() {
                    let replaced = index.replaced_callers(file);
                    if !replaced.is_empty() {
                        output
                            .call_execution
                            .entry(edge_inputs.interner.intern_path(path))
                            .or_default()
                            .replaced_callers = replaced;
                    }
                }
                let has_receivers = index.has_receiver_targets();
                for call in file.function_calls().iter().filter(|call| is_traversable_call(&index, call)) {
                    let (edge, mut site) = resolution.resolve(call);
                    if has_receivers {
                        index.add_receiver_targets(&mut site, &mut output.edges, &edge_inputs.interner);
                    }
                    if let Some(read) = index.split_getter_read(&mut site) {
                        output.sites.push(read);
                    }
                    output.edges.extend(edge);
                    output.sites.push(site);
                }
                output.sites.extend(resolution.unknown_sites(file));
                // Resolve JSX against the same lexical and export indexes as calls,
                // without treating rendered components as ordinary invocations.
                if plan.jsx_renders {
                    for &(reference, offset) in &file.value_flow.callbacks.jsx_renders {
                        let mut render = file.symbol_references()[reference].clone();
                        render.offset = offset;
                        if let (Some((from, to, _)), _) = resolution.resolve(&render) {
                            output.edges.push((from, to, EdgeKind::ReactRender));
                        }
                    }
                }
                if plan.assertion_owners {
                    output.assertion_sites.sites.extend(file.value_flow.inline_accessor_calls.iter()
                        .map(|call| ResolvedCallSite::unresolved_inline_accessor(&edge_inputs.interner, path, call)));
                }
            } else if plan.extends && namespaces_in_repo {
                // No call edge is wanted, but a construction that cannot be
                // followed into a namespace still keeps its classes quiet.
                for call in file.function_calls().iter().filter(|call| {
                    call.invocation == InvocationKind::Construct
                        && call.callee.contains('.')
                        && is_traversable_call(&index, call)
                }) {
                    resolution.resolve(call);
                }
            }
            if plan.extends {
                let (edges, classes) = resolution.class_bases(file);
                output.edges.extend(edges);
                output.classes.extend(classes);
                if namespaces_in_repo {
                    resolution.record_namespace_escapes(file);
                    output.escapes.extend(resolution.escapes.take());
                }
            }
            let opaque = resolution.opaque_external_members.take();
            if !opaque.is_empty() {
                output.opaque_external_members.insert(path.clone(), opaque);
            }
            let prerequisites = resolution.call_prerequisites.take();
            if !prerequisites.is_empty() {
                output.call_prerequisites.calls.insert(path.clone(), prerequisites);
            }
            resolution.collect_recursion_values(file, &mut output.call_prerequisites);
            Some(output)
        })
        .collect::<Vec<_>>();
    let mut export_prerequisites = fx_map();
    let export_names = if plan.calls {
        populate_callable_export_resolutions(
            edge_inputs,
            facts,
            resolver,
            &indexes,
            callable_export_resolutions,
            &mut export_prerequisites,
        )
    } else {
        None
    };
    let mut pass = merge_call_passes(per_file);
    pass.call_prerequisites.exports = export_prerequisites;
    for (module, file) in pass.modules.drain(..) {
        module_files.entry(module).or_default().insert(file);
    }
    if plan.calls {
        project_cross_file_receivers(edge_inputs, facts, resolver, &indexes, &mut pass);
        value_flow::prepare_constructor_routes(&mut pass, plan.assertion_owners);
        refine_value_calls(edge_inputs, facts, resolver, &indexes, &mut pass);
        value_flow::project_defaults(edge_inputs, facts, resolver, &indexes, &mut pass);
        if plan.assertion_owners {
            value_flow::project_builtin_callbacks(edge_inputs, facts, resolver, &indexes, &mut pass);
        }
        if module_lookup {
            value_flow::resolve_value_exports(
                edge_inputs,
                facts,
                resolver,
                &indexes,
                &pass,
                callable_export_resolutions,
            );
        }
        if let Some(export_names) = export_names.as_ref() {
            pass.edges.extend(project_value_import_selectors(
                edge_inputs, facts, resolver, &indexes, imports, export_names,
            ));
        }
    }
    #[cfg(feature = "test-instrumentation")]
    value_flow_metrics::record_parameters(pass.parameter_cache.computations());
    #[cfg(feature = "test-instrumentation")]
    value_flow_metrics::record_origins(pass.parameter_cache.origin_nodes());
    #[cfg(feature = "test-instrumentation")]
    value_flow_metrics::record_execution_steps(pass.parameter_cache.execution_steps());
    #[cfg(feature = "test-instrumentation")]
    value_flow_metrics::record_module_provider_checks(
        pass.parameter_cache.module_provider_checks(),
    );
    #[cfg(feature = "test-instrumentation")]
    value_flow_metrics::record_dependency_links(pass.parameter_cache.dependency_links());
    if namespaces_in_repo {
        let mut escapes = NamespaceEscapes::default();
        for (file, root) in pass.escapes.drain(..) {
            escapes.entry(file).or_default().insert(root);
        }
        mark_escaped_namespaces(&mut pass.classes, &escapes);
    }
    project_import_execution(edge_inputs, facts, &mut pass);
    index_runtime_members(imports, &pass, callable_export_resolutions, &indexes, facts, edge_inputs, resolver);
    pass
}
include!("cross_file_receivers.rs");
include!("module_catalog.rs");
include!("value_import_selectors.rs");
