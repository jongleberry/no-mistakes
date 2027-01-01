#[derive(Debug, Clone, Default)]
pub struct ExtractDemands {
    pub resources: bool,
    pub symbol_references: bool,
    pub injected_require: bool,
    pub per_item_calls: bool,
    pub query_chunk_proofs: bool,
    pub recursion_facts: bool,
    pub value_flow: bool,
    pub identifier_provenance: bool,
    pub call_eligibility: bool,
    pub scoped_transaction_handles: bool,
    pub held_client_facts: bool,
    pub checkout_methods: std::sync::Arc<[String]>,
    pub factory_end_groups: std::sync::Arc<[std::sync::Arc<[String]>]>,
}

pub fn extract_imports_from_program(program: &Program<'_>) -> Vec<ExtractedImport> {
    extract_import_facts_from_program(program).imports
}

pub fn extract_import_facts_from_program(program: &Program<'_>) -> ImportFacts {
    extract_import_facts_from_program_with_source(program, "")
}

pub fn extract_import_facts_from_program_with_source(
    program: &Program<'_>,
    source: &str,
) -> ImportFacts {
    extract_import_facts_from_program_with_source_and_resource_roots(program, source, true)
}

pub fn extract_import_facts_from_program_with_source_and_resource_roots(
    program: &Program<'_>,
    source: &str,
    collect_resource_roots: bool,
) -> ImportFacts {
    extract_import_facts_from_program_with_source_and_demands(
        program,
        source,
        collect_resource_roots,
        false,
        false,
    )
}

pub fn extract_import_facts_from_program_with_source_and_demands(
    program: &Program<'_>,
    source: &str,
    collect_resource_roots: bool,
    collect_per_item_calls: bool,
    collect_value_flow: bool,
) -> ImportFacts {
    extract_import_facts_with_plan_and_rhs_probe(
        program,
        source,
        ExtractDemands {
            resources: collect_resource_roots,
            symbol_references: true,
            per_item_calls: collect_per_item_calls,
            query_chunk_proofs: collect_per_item_calls,
            value_flow: collect_value_flow,
            identifier_provenance: collect_value_flow,
            ..Default::default()
        },
        None,
        None,
        #[cfg(feature = "test-instrumentation")]
        None,
    )
}

#[cfg(all(test, feature = "test-instrumentation"))]
fn extract_import_facts_with_rhs_probe(
    program: &Program<'_>,
    source: &str,
    collect_resource_roots: bool,
    collect_per_item_calls: bool,
    collect_value_flow: bool,
    collect_call_eligibility: bool,
    probe: Option<
        std::rc::Rc<
            std::cell::RefCell<extract_value_flow::inert_receiver_rhs::tests_support::Probe>,
        >,
    >,
) -> ImportFacts {
    extract_import_facts_with_plan_and_rhs_probe(
        program,
        source,
        ExtractDemands {
            resources: collect_resource_roots,
            symbol_references: true,
            per_item_calls: collect_per_item_calls,
            query_chunk_proofs: collect_per_item_calls,
            value_flow: collect_value_flow,
            identifier_provenance: collect_value_flow,
            call_eligibility: collect_call_eligibility,
            scoped_transaction_handles: false,
            held_client_facts: false,
            recursion_facts: false,
            checkout_methods: Default::default(),
            factory_end_groups: Default::default(),
            injected_require: false,
        },
        None,
        None,
        probe,
    )
}

pub fn extract_import_facts_with_demands_and_forwarders(
    program: &Program<'_>,
    source: &str,
    demands: ExtractDemands,
    forwarders: std::sync::Arc<FxHashSet<u32>>,
) -> ImportFacts {
    extract_import_facts_with_plan_and_rhs_probe(program, source, demands, Some(forwarders), None, #[cfg(feature = "test-instrumentation")] None)
}

pub fn extract_import_facts_with_prepared_mapper_bindings(
    program: &Program<'_>,
    source: &str,
    demands: ExtractDemands,
    forwarders: std::sync::Arc<FxHashSet<u32>>,
    mapper_bindings: FxHashMap<u32, u32>,
) -> ImportFacts {
    extract_import_facts_with_plan_and_rhs_probe(
        program,
        source,
        demands,
        Some(forwarders),
        Some(mapper_bindings),
        #[cfg(feature = "test-instrumentation")]
        None,
    )
}

/// Mapper scope is needed only for a candidate chunk loop with an inline mapper or a mutable array copy.
pub fn needs_chunk_mapper_bindings(program: &Program<'_>) -> bool {
    // The parser normalizes Unicode escapes in identifier names; a copy needs a second let.
    let source = program.source_text;
    let possible_mapper = source.contains("map") || source.contains('\\');
    let possible_copy = source.contains('[') && source.match_indices("let").nth(1).is_some();
    if !possible_mapper && !possible_copy {
        return false;
    }
    crate::hooks::record_work("ts_facts.chunk_mapper_demand_walks", 1);
    let mut demand = ChunkMapperDemand::default();
    demand.visit_program(program);
    demand.found || (demand.candidate && demand.mutable_copy)
}

#[derive(Default)]
struct ChunkMapperDemand {
    candidate: bool,
    mutable_copy: bool,
    inside_candidate: bool,
    found: bool,
}

impl<'a> Visit<'a> for ChunkMapperDemand {
    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        self.mutable_copy |= declaration.kind == VariableDeclarationKind::Let
            && declaration
                .declarations
                .iter()
                .any(|item| item.init.as_ref().is_some_and(bounded_array_literal));
        walk::walk_variable_declaration(self, declaration);
    }

    fn visit_for_statement(&mut self, statement: &oxc_ast::ast::ForStatement<'a>) {
        if self.found {
            return;
        }
        let previous = self.inside_candidate;
        self.inside_candidate |= chunk_header(statement).is_some();
        self.candidate |= self.inside_candidate;
        walk::walk_for_statement(self, statement);
        self.inside_candidate = previous;
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.found {
            return;
        }
        if self.inside_candidate
            && matches!(&call.callee, Expression::StaticMemberExpression(member) if member.property.name == "map")
            && matches!(
                call.arguments.as_slice(),
                [Argument::ArrowFunctionExpression(_) | Argument::FunctionExpression(_)]
            )
        {
            self.found = true;
            return;
        }
        walk::walk_call_expression(self, call);
    }
}
