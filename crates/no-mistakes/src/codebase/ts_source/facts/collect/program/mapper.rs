use no_mistakes_ts_facts::extract::needs_chunk_mapper_bindings;
use oxc_ast::ast::Program;
use oxc_semantic::SemanticBuilderReturn;

pub(super) fn needs_call_semantic(
    program: &Program<'_>,
    source: &str,
    plan: super::TsFactPlan,
) -> bool {
    // A contextual Pick needs lexical bindings for both the parameter and its type.
    plan.trpc_calls
        || plan.trpc_router
        || (plan.call_sites
            && program.source_type.is_typescript()
            && source.contains("typeof")
            && source.contains("import"))
}

pub(super) fn prepare<'a>(
    program: &'a Program<'a>,
    query_chunk_proofs: bool,
    needs_semantic: bool,
    build_queue_semantic: bool,
    observe_json_keys: bool,
) -> (Option<SemanticBuilderReturn<'a>>, bool) {
    let mapper_bindings_needed = query_chunk_proofs && needs_chunk_mapper_bindings(program);
    let build_mapper_semantic = needs_semantic && mapper_bindings_needed && !build_queue_semantic;
    let additional_semantic =
        (build_queue_semantic || build_mapper_semantic || (needs_semantic && observe_json_keys))
            .then(|| {
                if build_mapper_semantic {
                    no_mistakes_ts_facts::hooks::record_work(
                        "ts_facts.chunk_mapper_semantic_builds",
                        1,
                    );
                }
                super::super::semantic_for_program(program)
            });
    (additional_semantic, mapper_bindings_needed)
}

pub(super) fn binding_spans(
    semantic: Option<&SemanticBuilderReturn<'_>>,
    mapper_bindings_needed: bool,
) -> crate::fx::FxHashMap<u32, u32> {
    semantic
        .filter(|_| mapper_bindings_needed)
        .map(|built| no_mistakes_ts_facts::ast::value_binding_spans_from_semantic(&built.semantic))
        .unwrap_or_default()
}
