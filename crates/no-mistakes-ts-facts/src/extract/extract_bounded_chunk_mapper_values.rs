impl MapperReads<'_, '_> {
    fn record_return(&mut self, value: Option<&Expression<'_>>) {
        if let Some(Expression::ConditionalExpression(branch)) =
            value.map(Expression::get_inner_expression)
        {
            let guarded = self.visit_guarded_branches(
                &branch.test,
                &branch.consequent,
                Some(&branch.alternate),
                |reads, arm| reads.record_return(Some(arm)),
            );
            self.parameter_return |= guarded && distinct_scalar_results(
                branch.consequent.get_inner_expression(),
                branch.alternate.get_inner_expression(),
            );
            return;
        }
        if let Some(Expression::LogicalExpression(logical)) =
            value.map(Expression::get_inner_expression)
        {
            use oxc_ast::ast::LogicalOperator;
            let left = crate::syntax_helpers::unwrap_ts_wrappers(&logical.left);
            let take_right = match logical.operator {
                LogicalOperator::And => literal_truthiness(left),
                LogicalOperator::Or => literal_truthiness(left).map(|truthy| !truthy),
                LogicalOperator::Coalesce => self.scalar_fallback(left).then_some({
                    matches!(left, Expression::NullLiteral(_) | Expression::Identifier(_))
                }),
            };
            if let Some(right) = take_right {
                self.record_return(Some(if right { &logical.right } else { left }));
                return;
            }
            // Both operands can supply the result. A scalar fallback is safe
            // under an element-dependent left operand, as for a conditional.
            let previous_return = std::mem::take(&mut self.parameter_return);
            self.record_return(Some(&logical.left));
            let fallback = self.literal_fallback;
            self.literal_fallback |= self.parameter_return;
            self.parameter_return |= previous_return;
            self.record_return(Some(&logical.right));
            self.literal_fallback = fallback;
            return;
        }
        self.parameter = false;
        if let Some(value) = value {
            self.visit_expression(value);
        }
        let known_literal = value.and_then(|value| self.identifier_binding(value))
            .is_some_and(|binding| self.proven_binding(&binding) && self.literal_bindings.contains(&binding));
        self.parameter &= !known_literal;
        self.parameter_return |= self.parameter;
        self.supported_returns &=
            self.parameter || (self.literal_fallback && (known_literal || value.is_some_and(|value| self.scalar_fallback(value))));
    }

    fn scalar_fallback(&self, value: &Expression<'_>) -> bool {
        let value = crate::syntax_helpers::unwrap_ts_wrappers(value);
        scalar_overwrite(value)
            || (matches!(value, Expression::Identifier(id) if id.name == "undefined"
                && !self.spans.contains_key(&id.span.start))
                && matches!(self.collector.value_expression(value), extract_value_flow::ValueExpression::Undefined))
    }

    fn visit_guarded_branches<T>(
        &mut self,
        test: &Expression<'_>,
        consequent: &T,
        alternate: Option<&T>,
        mut visit: impl FnMut(&mut Self, &T),
    ) -> bool {
        self.parameter = false;
        self.visit_expression(test);
        let guarded = self.parameter;
        let fallback = self.literal_fallback;
        self.literal_fallback |= self.parameter;
        let equality = self.literal_equality(test);
        let depth = self.literal_bindings.len();
        for (arm, truth) in [(Some(consequent), true), (alternate, false)] {
            if let Some(arm) = arm {
                self.literal_bindings.extend(
                    equality.filter(|(_, equal)| *equal == truth).map(|(binding, _)| binding),
                );
                visit(self, arm);
                self.literal_bindings.truncate(depth);
            }
        }
        self.literal_fallback = fallback;
        guarded
    }

    fn proven_binding(&self, binding: &u32) -> bool {
        !self.mutated_elements.contains(&self.element_origin(*binding))
            && (self.parameters.contains(binding) || self.derived.contains(binding))
    }

    fn element_origin(&self, binding: u32) -> u32 {
        self.element_aliases.get(&binding).copied().unwrap_or(binding)
    }

    fn identifier_binding(&self, expression: &Expression<'_>) -> Option<u32> {
        let Expression::Identifier(id) = expression.get_inner_expression() else {
            return None;
        };
        self.spans.get(&id.span.start).copied()
    }

    fn literal_equality(&self, test: &Expression<'_>) -> Option<(u32, bool)> {
        let Expression::BinaryExpression(test) = test.get_inner_expression() else {
            return None;
        };
        let equal = match test.operator {
            BinaryOperator::StrictEquality => true,
            BinaryOperator::StrictInequality => false,
            _ => return None,
        };
        let identifier = if scalar_overwrite(&test.right) {
            &test.left
        } else if scalar_overwrite(&test.left) {
            &test.right
        } else {
            return None;
        };
        self.identifier_binding(identifier).map(|binding| (binding, equal))
    }

    fn invalidate_parameter(&mut self, offset: u32) {
        if let Some(binding) = self.spans.get(&offset) {
            self.parameters.remove(binding);
            if self.element_aliases.remove(binding).is_some() {
                self.derived.remove(binding);
            }
        }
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

fn distinct_scalar_results(left: &Expression<'_>, right: &Expression<'_>) -> bool {
    use Expression::*;
    if !scalar_overwrite(left) || !scalar_overwrite(right) {
        return false;
    }
    match (left, right) {
        (StringLiteral(a), StringLiteral(b)) => a.value != b.value,
        (NumericLiteral(a), NumericLiteral(b)) => a.value != b.value,
        (BooleanLiteral(a), BooleanLiteral(b)) => a.value != b.value,
        (BigIntLiteral(a), BigIntLiteral(b)) => a.value != b.value,
        (NullLiteral(_), NullLiteral(_)) => false,
        (TemplateLiteral(a), TemplateLiteral(b)) => a.single_quasi() != b.single_quasi(),
        (TemplateLiteral(a), StringLiteral(b)) | (StringLiteral(b), TemplateLiteral(a)) => {
            a.single_quasi() != Some(b.value)
        }
        _ => true,
    }
}
