impl ChunkCalls<'_, '_> {
    fn invalidate_references(&mut self, expression: &Expression<'_>, include_members: bool) {
        if !include_members && expression.get_inner_expression().as_member_expression().is_some() {
            let mut origins = FxHashSet::default();
            self.retained_origins(expression, false, &mut origins);
            self.invalidated.extend(origins);
            return;
        }
        for name in cursor_plain_references(expression, include_members) {
            if let Some(binding) = self.values.get(name.as_str()) {
                self.invalidated.extend(binding.retained_origins(false));
            }
        }
    }

    fn alternative_alias_origins(&self, expression: &Expression<'_>, origins: &mut FxHashSet<u32>) {
        let expression = crate::syntax_helpers::unwrap_ts_wrappers(expression);
        if let Some((left, right)) = chunk_alternatives(expression) {
            self.alternative_alias_origins(left, origins);
            self.alternative_alias_origins(right, origins);
        } else if let Some(binding) = self.alias_binding(expression) {
            origins.extend(binding.direct_origins());
        }
    }

    fn retained_origins(
        &self,
        expression: &Expression<'_>,
        spread: bool,
        origins: &mut FxHashSet<u32>,
    ) {
        use oxc_ast::ast::ArrayExpressionElement;

        let expression = crate::syntax_helpers::unwrap_ts_wrappers(expression);
        if let Expression::ArrayExpression(array) = expression {
            for element in &array.elements {
                match element {
                    ArrayExpressionElement::SpreadElement(spread) => {
                        self.retained_origins(&spread.argument, true, origins);
                    }
                    _ => {
                        if let Some(expression) = element.as_expression() {
                            self.retained_origins(expression, false, origins);
                        }
                    }
                }
            }
        } else if let Expression::ObjectExpression(object) = expression {
            use oxc_ast::ast::ObjectPropertyKind;
            for property in &object.properties {
                match property {
                    ObjectPropertyKind::ObjectProperty(property) => {
                        self.retained_origins(&property.value, false, origins);
                    }
                    ObjectPropertyKind::SpreadProperty(property) => {
                        self.retained_origins(&property.argument, true, origins);
                    }
                    ObjectPropertyKind::MethodProperty(_) => {}
                }
            }
        } else if let Some((left, right)) = chunk_alternatives(expression) {
            self.retained_origins(left, spread, origins);
            self.retained_origins(right, spread, origins);
        } else if let Expression::TaggedTemplateExpression(tagged) = expression {
            for argument in &tagged.quasi.expressions {
                self.retained_origins(argument, false, origins);
            }
        } else if let Some(member) = expression.as_member_expression() {
            // Member reads can expose references contained in the receiver without
            // exposing the receiver itself (for example, reading an array's length).
            self.retained_origins(member.object(), true, origins);
        } else if let Some(binding) = self.alias_binding(expression) {
            origins.extend(binding.retained_origins(spread));
        } else if !matches!(expression, Expression::CallExpression(call)
            if self.read_only_map_result(call).is_some() || self.is_batch_slice_copy(call))
        {
            // Fall back to referenced bindings when the result is not proven fresh.
            let references = self.callback_escape_references(expression)
                .unwrap_or_else(|| cursor_plain_references(expression, false));
            for name in references {
                if let Some(binding) = self.values.get(name.as_str()) {
                    origins.extend(binding.retained_origins(false));
                }
            }
        }
    }
}

fn chunk_alternatives<'e, 'a>(
    expression: &'e Expression<'a>,
) -> Option<(&'e Expression<'a>, &'e Expression<'a>)> {
    match expression {
        Expression::ConditionalExpression(conditional) => {
            Some((&conditional.consequent, &conditional.alternate))
        }
        Expression::LogicalExpression(logical) => Some((&logical.left, &logical.right)),
        _ => None,
    }
}

impl ChunkCalls<'_, '_> {
    fn callback_escape_references(&self, expression: &Expression<'_>) -> Option<FxHashSet<String>> {
        if !matches!(expression, Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)) {
            return None;
        }
        let mut captures = ChunkCaptures { calls: self, names: FxHashSet::default() };
        captures.visit_expression(expression);
        Some(captures.names)
    }
}

struct ChunkCaptures<'b, 'c, 'a> {
    calls: &'b ChunkCalls<'c, 'a>,
    names: FxHashSet<String>,
}

impl<'a> Visit<'a> for ChunkCaptures<'_, '_, '_> {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        let spans = &self.calls.collector.bounded_domains.value_binding_spans;
        if let Some(binding) = self.calls.values.get(id.name.as_str()) {
            if spans.get(&id.span.start).is_none_or(|offset|
                *offset == binding_offset(spans, binding.declaration))
            {
                self.names.insert(id.name.to_string());
            }
        }
    }

    fn visit_expression(&mut self, expression: &Expression<'a>) {
        // Assignment targets are visited separately and still count as writes.
        if !matches!(expression, Expression::StaticMemberExpression(member)
            if member.property.name == "length" && matches!(member.object, Expression::Identifier(_))
                && self.calls.argument(&member.object) == ChunkValue::Batch)
        {
            walk::walk_expression(self, expression);
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        // A lookup or fresh copy cannot write its receiver. Its arguments still can.
        if matches!(&call.callee, Expression::StaticMemberExpression(member)
            if !call.optional && !member.optional
                && matches!(member.property.name.as_str(), "slice" | "includes" | "indexOf" | "lastIndexOf")
                && matches!(&member.object, Expression::Identifier(_))
                && self.calls.argument(&member.object) == ChunkValue::Batch)
        {
            for argument in &call.arguments {
                self.visit_argument(argument);
            }
        } else {
            walk::walk_call_expression(self, call);
        }
    }
}
