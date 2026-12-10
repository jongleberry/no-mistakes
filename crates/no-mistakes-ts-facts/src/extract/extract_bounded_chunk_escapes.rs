impl<'a> ChunkCalls<'_, 'a> {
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
        } else if let Some(binding) = self.alias_binding(expression) {
            // A spread copies elements and preserves references to any nested batches.
            if !spread || binding.value == ChunkValue::PerItem {
                origins.insert(binding.origin);
            }
            origins.extend(binding.contained.iter().copied());
        } else if !matches!(expression, Expression::CallExpression(call)
            if self.read_only_map_result(call).is_some())
        {
            // Fall back to referenced bindings when the result is not proven fresh.
            for name in cursor_plain_references(expression, false) {
                if let Some(binding) = self.values.get(name.as_str()) {
                    origins.insert(binding.origin);
                    origins.extend(binding.contained.iter().copied());
                }
            }
        }
    }
}
