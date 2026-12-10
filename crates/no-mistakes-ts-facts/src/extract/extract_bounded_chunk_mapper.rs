fn mapper_value(
    mapper: &Expression<'_>,
    spans: &FxHashMap<u32, u32>,
    tracked: &FxHashMap<&str, ChunkBinding>,
) -> Option<ChunkValue> {
    let params = match mapper {
        Expression::ArrowFunctionExpression(function) => &function.params,
        Expression::FunctionExpression(function) => &function.params,
        _ => return None,
    };
    let bindings = params
        .items
        .iter()
        .flat_map(|param| param.pattern.get_binding_identifiers())
        .map(|identifier| binding_offset(spans, identifier.span.start))
        .collect();
    let mut reads = MapperReads {
        spans,
        bindings,
        tracked,
        parameter: false,
        captures: false,
        return_dependency: None,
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
    } else if reads.return_dependency == Some(true) {
        Some(ChunkValue::Batch)
    } else {
        Some(ChunkValue::PerItem)
    }
}

fn binding_offset(spans: &FxHashMap<u32, u32>, identifier: u32) -> u32 {
    spans.get(&identifier).copied().unwrap_or(identifier)
}

struct MapperReads<'a, 'c> {
    spans: &'c FxHashMap<u32, u32>,
    bindings: FxHashSet<u32>,
    tracked: &'c FxHashMap<&'a str, ChunkBinding>,
    parameter: bool,
    captures: bool,
    return_dependency: Option<bool>,
    nested: bool,
}

impl MapperReads<'_, '_> {
    fn record_return(&mut self, value: Option<&Expression<'_>>) {
        self.parameter = false;
        if let Some(value) = value {
            self.visit_expression(value);
        }
        self.return_dependency = Some(self.return_dependency.unwrap_or(true) && self.parameter);
    }
}

impl<'a> Visit<'a> for MapperReads<'_, '_> {
    fn visit_identifier_reference(&mut self, reference: &IdentifierReference<'a>) {
        let offset = self.spans.get(&reference.span.start);
        self.parameter |= !self.nested && offset.is_some_and(|binding| self.bindings.contains(binding));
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

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        if self.nested || declaration.kind != VariableDeclarationKind::Const {
            walk::walk_variable_declaration(self, declaration);
            return;
        }
        for declarator in &declaration.declarations {
            self.parameter = false;
            self.visit_variable_declarator(declarator);
            if let (true, Some(identifier)) = (self.parameter, declarator.id.get_binding_identifier()) {
                self.bindings.insert(binding_offset(self.spans, identifier.span.start));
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

/// Mapper scope is needed only for a candidate chunk loop with an inline mapper.
pub fn needs_chunk_mapper_bindings(program: &Program<'_>) -> bool {
    // The parser normalizes Unicode escapes in identifier names.
    if !program.source_text.contains("map") && !program.source_text.contains('\\') {
        return false;
    }
    let mut demand = ChunkMapperDemand::default();
    demand.visit_program(program);
    demand.found
}

#[derive(Default)]
struct ChunkMapperDemand {
    inside_candidate: bool,
    found: bool,
}

impl<'a> Visit<'a> for ChunkMapperDemand {
    fn visit_for_statement(&mut self, statement: &oxc_ast::ast::ForStatement<'a>) {
        if self.found {
            return;
        }
        let previous = self.inside_candidate;
        self.inside_candidate |= matches!(&statement.update, Some(Expression::AssignmentExpression(update))
            if update.operator == oxc_ast::ast::AssignmentOperator::Addition);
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
