mod non_loader_require;
include!("extract_entrypoints_demands.rs");

fn extract_import_facts_with_plan_and_rhs_probe(
    program: &Program<'_>,
    source: &str,
    plan: ExtractDemands,
    forwarders: Option<std::sync::Arc<FxHashSet<u32>>>,
    prepared_mapper_bindings: Option<FxHashMap<u32, u32>>,
    #[cfg(feature = "test-instrumentation")] probe: Option<
        std::rc::Rc<
            std::cell::RefCell<extract_value_flow::inert_receiver_rhs::tests_support::Probe>,
        >,
    >,
) -> ImportFacts {
    let mapper_semantic = (prepared_mapper_bindings.is_none()
        && plan.query_chunk_proofs
        && needs_chunk_mapper_bindings(program))
    .then(|| {
        crate::hooks::record_work("ts_facts.chunk_mapper_semantic_builds", 1);
        oxc_semantic::SemanticBuilder::new()
            .with_build_nodes(true)
            .build(program)
    });
    let forwarders = forwarders.or_else(|| {
        mapper_semantic.as_ref().map(|built| {
            std::sync::Arc::new(crate::module_facts::arguments::transparent_receiver_writes(
                &built.semantic,
            ))
        })
    });
    let bindings = prepared_mapper_bindings.or_else(|| {
        mapper_semantic
            .as_ref()
            .map(|built| crate::ast::value_binding_spans_from_semantic(&built.semantic))
    });
    let collector = crate::hooks::trace_current_file(
        crate::hooks::FilePass::ValueFlowExtract,
        source.len() as u64,
        || {
            let mut collector = ImportCollector {
                transparent_receiver_writes: forwarders.unwrap_or_else(|| {
                    crate::module_facts::arguments::transparent_receiver_writes_from_program(
                        program,
                    )
                }),
                collect_per_item_calls: plan.per_item_calls || plan.query_chunk_proofs,
                collect_query_chunk_proofs: plan.query_chunk_proofs,
                collect_recursion_facts: plan.recursion_facts,
                collect_value_flow: plan.value_flow,
                collect_identifier_provenance: plan.identifier_provenance,
                collect_call_eligibility: plan.call_eligibility,
                collect_symbol_references: plan.symbol_references || plan.value_flow,
                line_starts: import_line_starts(source),
                collect_resource_roots: plan.resources,
                sloppy_script: program.source_type.is_javascript()
                    && !program.source_type.is_strict()
                    && !program.has_use_strict_directive(),
                ..ImportCollector::default()
            };
            if plan.injected_require {
                collector.created_requires.parameter_scopes = Some(fx_map());
            }
            #[cfg(feature = "test-instrumentation")]
            {
                collector.fresh_receiver_effects.rhs_probe = probe;
            }
            collector.value_flow.scoped_handles.enabled = plan.scoped_transaction_handles;
            collector.value_flow.held_client.enabled = plan.held_client_facts;
            collector.checkout_methods = plan.checkout_methods;
            collector.factory_end_groups = plan.factory_end_groups;
            // Establish the file lexical environment before visiting expressions so a
            // later declaration cannot make an earlier global-looking call resolve to
            // a built-in. This is collection from the already parsed Program, not a
            // second source pass.
            collector.local_stack.push(fx_set());
            // Annotation shadow lookup reserves index zero for the program type scope.
            collector.type_local_stack.push(fx_set());
            collector.lexical_scope_ids.push(0);
            collector.lexical_scope_parents.insert(0, None);
            collector.next_lexical_scope_id = 1;
            predeclare_program_value_bindings(&mut collector, program);
            collector.bounded_domains.value_binding_spans = bindings.unwrap_or_default();
            if plan.query_chunk_proofs && !collector.bounded_domains.value_binding_spans.is_empty()
            {
                let domains = &mut collector.bounded_domains;
                domains
                    .sources
                    .collect(program, &domains.value_binding_spans);
            }
            let local_type_names = local_type_declaration_names(program);
            collector
                .exported_functions
                .extend(later_named_value_exports(program, &local_type_names));
            collector
                .exported_functions
                .extend(later_default_export_value_names(program));
            collector
                .later_exported_type_names
                .extend(later_named_type_exports(program, &local_type_names));
            collector.visit_program(program);
            collector
        },
    );
    crate::hooks::trace_current_file(
        crate::hooks::FilePass::ValueFlowFinalize,
        source.len() as u64,
        || finish_import_facts(collector, program),
    )
}

include!("extract_entrypoints_finish.rs");
include!("extract_entrypoints_test_modules.rs");
