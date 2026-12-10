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
    let parameters = params
        .items
        .iter()
        .flat_map(|param| param.pattern.get_binding_identifiers())
        .map(|identifier| binding_offset(spans, identifier.span.start))
        .collect();
    let mut reads = MapperReads {
        spans,
        parameters,
        derived: FxHashSet::default(),
        tracked,
        parameter: false,
        captures: false,
        supported_returns: true,
        parameter_return: false,
        literal_fallback: false,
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
    spans: &'c FxHashMap<u32, u32>,
    parameters: FxHashSet<u32>,
    derived: FxHashSet<u32>,
    tracked: &'c FxHashMap<&'a str, ChunkBinding>,
    parameter: bool,
    captures: bool,
    supported_returns: bool,
    parameter_return: bool,
    literal_fallback: bool,
    nested: bool,
}

impl MapperReads<'_, '_> {
    fn record_return(&mut self, value: Option<&Expression<'_>>) {
        self.parameter = false;
        if let Some(value) = value {
            self.visit_expression(value);
        }
        self.parameter_return |= self.parameter;
        self.supported_returns &=
            self.parameter || (self.literal_fallback && value.is_some_and(scalar_overwrite));
    }

    fn record_projected_bindings(&mut self, pattern: &BindingPattern<'_>) {
        match pattern {
            BindingPattern::BindingIdentifier(id) => {
                self.derived.insert(binding_offset(self.spans, id.span.start));
            }
            BindingPattern::ObjectPattern(object) => {
                for property in &object.properties {
                    self.record_projected_bindings(&property.value);
                }
                if let Some(rest) = &object.rest {
                    self.record_projected_bindings(&rest.argument);
                }
            }
            BindingPattern::ArrayPattern(array) => {
                for element in array.elements.iter().flatten() {
                    self.record_projected_bindings(element);
                }
                if let Some(rest) = &array.rest {
                    self.record_projected_bindings(&rest.argument);
                }
            }
            // A default can emit a value independent of the element.
            BindingPattern::AssignmentPattern(_) => {}
        }
    }
}

impl<'a> Visit<'a> for MapperReads<'_, '_> {
    fn visit_identifier_reference(&mut self, reference: &IdentifierReference<'a>) {
        let offset = self.spans.get(&reference.span.start);
        self.parameter |= !self.nested && offset.is_some_and(|binding| {
            self.parameters.contains(binding) || self.derived.contains(binding)
        });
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
        self.parameter = false;
        self.visit_expression(&statement.test);
        let fallback = self.literal_fallback;
        self.literal_fallback |= self.parameter;
        self.visit_statement(&statement.consequent);
        if let Some(alternate) = &statement.alternate {
            self.visit_statement(alternate);
        }
        self.literal_fallback = fallback;
    }

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        if self.nested || declaration.kind != VariableDeclarationKind::Const {
            walk::walk_variable_declaration(self, declaration);
            return;
        }
        for declarator in &declaration.declarations {
            self.parameter = false;
            self.visit_variable_declarator(declarator);
            let direct_parameter = matches!(
                declarator.init.as_ref().map(Expression::get_inner_expression),
                Some(Expression::Identifier(id)) if self.spans.get(&id.span.start)
                    .is_some_and(|binding| self.parameters.contains(binding))
            );
            if direct_parameter || (self.parameter && declarator.id.get_binding_identifier().is_some()) {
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
