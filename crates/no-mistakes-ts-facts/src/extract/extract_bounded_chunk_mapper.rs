fn mapper_value(
    mapper: &Expression<'_>,
    collector: &ImportCollector,
    tracked: &FxHashMap<&str, ChunkBinding>,
) -> Option<ChunkValue> {
    let spans = &collector.bounded_domains.value_binding_spans;
    let params = match mapper {
        Expression::ArrowFunctionExpression(function) => &function.params,
        Expression::FunctionExpression(function) => &function.params,
        _ => return None,
    };
    let parameters = params
        .items
        .iter()
        .flat_map(|param| param.pattern.get_binding_identifiers())
        .map(|identifier| binding_offset(spans, identifier.span.start))
        .collect();
    let mut reads = MapperReads {
        collector,
        spans,
        parameters,
        derived: FxHashSet::default(),
        element_aliases: FxHashMap::default(),
        mutated_elements: FxHashSet::default(),
        tracked,
        parameter: false,
        captures: false,
        supported_returns: true,
        parameter_return: false,
        literal_fallback: false,
        literal_bindings: Vec::new(),
        nested: false,
    };
    reads.visit_formal_parameters(params);
    match mapper {
        Expression::ArrowFunctionExpression(function) => {
            if let Some(expression) = function.get_expression() {
                reads.record_return(Some(expression));
            } else {
                reads.visit_arrow_function_body(&function.body);
            }
        }
        Expression::FunctionExpression(function) => {
            if let Some(body) = &function.body {
                reads.visit_function_body(body);
            }
        }
        _ => {}
    }
    if reads.captures {
        None
    } else if reads.supported_returns && reads.parameter_return {
        Some(ChunkValue::Batch)
    } else {
        Some(ChunkValue::PerItem)
    }
}

fn binding_offset(spans: &FxHashMap<u32, u32>, identifier: u32) -> u32 {
    spans.get(&identifier).copied().unwrap_or(identifier)
}

struct MapperReads<'a, 'c> {
    collector: &'c ImportCollector,
    spans: &'c FxHashMap<u32, u32>,
    parameters: FxHashSet<u32>,
    derived: FxHashSet<u32>,
    element_aliases: FxHashMap<u32, u32>,
    mutated_elements: FxHashSet<u32>,
    tracked: &'c FxHashMap<&'a str, ChunkBinding>,
    parameter: bool,
    captures: bool,
    supported_returns: bool,
    parameter_return: bool,
    literal_fallback: bool,
    literal_bindings: Vec<u32>,
    nested: bool,
}

impl<'a> Visit<'a> for MapperReads<'_, '_> {
    fn visit_identifier_reference(&mut self, reference: &IdentifierReference<'a>) {
        let offset = self.spans.get(&reference.span.start);
        self.parameter |= !self.nested && offset.is_some_and(|binding| self.proven_binding(binding));
        self.captures |= self
            .tracked
            .get(reference.name.as_str())
            .is_some_and(|tracked| {
                !tracked.counter_snapshot
                    && offset.is_none_or(|binding| {
                        *binding == binding_offset(self.spans, tracked.declaration)
                    })
            });
    }

    fn visit_return_statement(&mut self, statement: &oxc_ast::ast::ReturnStatement<'a>) {
        if self.nested {
            walk::walk_return_statement(self, statement);
        } else {
            self.record_return(statement.argument.as_ref());
        }
    }

    fn visit_if_statement(&mut self, statement: &oxc_ast::ast::IfStatement<'a>) {
        if self.nested {
            walk::walk_if_statement(self, statement);
            return;
        }
        self.visit_guarded_branches(
            &statement.test,
            &statement.consequent,
            statement.alternate.as_ref(),
            Self::visit_statement,
        );
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        extract_value_flow::root_targets::for_each_root(&assignment.left, |_, offset| {
            self.invalidate_parameter(offset);
        });
        if let Some((root, true)) = chunk_assignment_root(&assignment.left) {
            let binding = binding_offset(self.spans, root.span.start);
            if self.parameters.contains(&binding) || self.element_aliases.contains_key(&binding) {
                self.mutated_elements.insert(self.element_origin(binding));
            }
        }
        walk::walk_assignment_expression(self, assignment);
    }

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        if self.nested || declaration.kind != VariableDeclarationKind::Const {
            walk::walk_variable_declaration(self, declaration);
            return;
        }
        for declarator in &declaration.declarations {
            self.parameter = false;
            self.visit_variable_declarator(declarator);
            let source = declarator.init.as_ref().and_then(|init| self.identifier_binding(init));
            if let Some((id, origin)) = declarator.id.get_binding_identifier().zip(
                source
                    .filter(|binding| self.parameters.contains(binding) || self.element_aliases.contains_key(binding))
                    .map(|binding| self.element_origin(binding)),
            ) {
                self.element_aliases.insert(binding_offset(self.spans, id.span.start), origin);
            }
            let direct_parameter = source.is_some_and(|binding| {
                self.parameters.contains(&binding) && self.proven_binding(&binding)
            });
            if (direct_parameter && declarator.id.get_binding_identifier().is_none())
                || (self.parameter && declarator.id.get_binding_identifier().is_some())
            {
                self.record_projected_bindings(&declarator.id);
            }
        }
    }

    fn visit_function(&mut self, function: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        let nested = std::mem::replace(&mut self.nested, true);
        walk::walk_function(self, function, flags);
        self.nested = nested;
    }

    fn visit_arrow_function_expression(&mut self, function: &ArrowFunctionExpression<'a>) {
        let nested = std::mem::replace(&mut self.nested, true);
        walk::walk_arrow_function_expression(self, function);
        self.nested = nested;
    }

    fn visit_sequence_expression(&mut self, sequence: &oxc_ast::ast::SequenceExpression<'a>) {
        if let Some((value, effects)) = sequence.expressions.split_last() {
            let nested = std::mem::replace(&mut self.nested, true);
            for effect in effects {
                self.visit_expression(effect);
            }
            self.nested = nested;
            self.visit_expression(value);
        }
    }

    fn visit_ts_type(&mut self, _: &oxc_ast::ast::TSType<'a>) {}
}
