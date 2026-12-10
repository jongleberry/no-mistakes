impl<'a> ChunkCalls<'_, 'a> {
    fn alternative_alias_origins(&self, expression: &Expression<'_>, origins: &mut FxHashSet<&'a str>) {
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
        origins: &mut FxHashSet<&'a str>,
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
            let references = callback_escape_references(expression)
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

fn callback_escape_references(expression: &Expression<'_>) -> Option<FxHashSet<String>> {
    let params = match expression {
        Expression::ArrowFunctionExpression(function) => &function.params,
        Expression::FunctionExpression(function) => &function.params,
        _ => return None,
    };

    struct CalledReceivers(FxHashSet<String>);

    impl<'a> Visit<'a> for CalledReceivers {
        fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
            // Array slice reads its receiver and returns a copy.
            if !matches!(&call.callee, Expression::StaticMemberExpression(member)
                if member.property.name == "slice")
            {
                self.0.extend(cursor_plain_references(&call.callee, true));
            }
            walk::walk_call_expression(self, call);
        }
    }

    let mut references = CalledReceivers(cursor_plain_references(expression, false));
    references.visit_expression(expression);
    for binding in params.items.iter().flat_map(|param| param.pattern.get_binding_identifiers()) {
        references.0.remove(binding.name.as_str());
    }
    Some(references.0)
}
