struct ChunkCalls<'c, 'a> {
    collector: &'c ImportCollector,
    guards: &'c CursorGuards,
    written_roots: FxHashSet<&'c str>,
    counter: &'a str,
    array: &'a str,
    step: ChunkStep<'a>,
    batches: FxHashSet<&'a str>,
    offsets: Vec<u32>,
}

impl ChunkCalls<'_, '_> {
    fn is_slice(&self, call: &CallExpression<'_>, member: &StaticMemberExpression<'_>) -> bool {
        let [start, end] = call.arguments.as_slice() else {
            return false;
        };
        member.property.name == "slice"
            && matches!(&member.object, Expression::Identifier(id) if id.name == self.array)
            && matches!(start.as_expression(), Some(Expression::Identifier(id)) if id.name == self.counter)
            && matches!(end.as_expression(), Some(Expression::BinaryExpression(end))
                if end.operator == BinaryOperator::Addition
                    && matches!(&end.left, Expression::Identifier(id) if id.name == self.counter)
                    && self.collector.same_chunk_end(&end.right, self.step))
    }

    // None rejects a per-item argument; Some records whether the argument carries a batch.
    fn argument(&self, expression: &Expression<'_>) -> Option<bool> {
        use oxc_ast::ast::ArrayExpressionElement;
        let expression = crate::syntax_helpers::unwrap_ts_wrappers(expression);
        match expression {
            Expression::Identifier(id) if self.batches.contains(id.name.as_str()) => {
                return Some(true);
            }
            Expression::CallExpression(call) if !call.optional => {
                if let Expression::StaticMemberExpression(member) = &call.callee {
                    if !member.optional
                        && (self.is_slice(call, member)
                            || (member.property.name == "map"
                                && matches!(call.arguments.as_slice(), [arg] if arg.as_expression().is_some())
                                && self.argument(&member.object) == Some(true)))
                    {
                        return Some(true);
                    }
                }
            }
            Expression::ArrayExpression(array) => {
                return any_chunk_argument(array.elements.iter().map(|element| match element {
                    ArrayExpressionElement::SpreadElement(spread) => self.spread(&spread.argument),
                    _ => self.argument(element.as_expression()?),
                }));
            }
            _ => {}
        }
        let references = cursor_plain_references(expression, true);
        (!references.contains(self.counter)
            && !references.iter().any(|name| self.batches.contains(name.as_str())))
        .then_some(false)
    }

    fn spread(&self, expression: &Expression<'_>) -> Option<bool> {
        self.argument(expression).filter(|matched| *matched)
    }
}

impl<'a> Visit<'a> for ChunkCalls<'_, 'a> {
    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        let mut declared = Vec::new();
        for statement in &block.body {
            if let Statement::VariableDeclaration(decl) = statement {
                if decl.kind == VariableDeclarationKind::Const {
                    for binding in &decl.declarations {
                        self.visit_variable_declarator(binding);
                        let Some(identifier) = binding.id.get_binding_identifier() else {
                            continue;
                        };
                        let name = identifier.name.as_str();
                        if !self.guards.shadowed_bindings.contains(name)
                            && !self.written_roots.contains(name)
                            && binding.init.as_ref().is_some_and(|init| self.argument(init) == Some(true))
                        {
                            self.batches.insert(name);
                            declared.push(name);
                        }
                    }
                    continue;
                }
            }
            self.visit_statement(statement);
        }
        for name in declared {
            self.batches.remove(name);
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let matches = any_chunk_argument(call.arguments.iter().map(|arg| match arg {
            Argument::SpreadElement(spread) => self.spread(&spread.argument),
            _ => self.argument(arg.as_expression()?),
        }));
        if matches == Some(true)
            && !cursor_plain_references(&call.callee, true).contains(self.counter)
        {
            self.offsets.push(call.span.start);
        }
        walk::walk_call_expression(self, call);
    }

    // The mapper executes per element even when its result supplies a whole batch.
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
    fn visit_function(&mut self, _: &Function<'a>, _: oxc_syntax::scope::ScopeFlags) {}
}

fn any_chunk_argument(mut arguments: impl Iterator<Item = Option<bool>>) -> Option<bool> {
    arguments.try_fold(false, |found, arg| Some(found | arg?))
}
