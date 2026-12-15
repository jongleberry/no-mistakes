impl MapperReads<'_, '_> {
    fn visit_sequence_value(&mut self, sequence: &oxc_ast::ast::SequenceExpression<'_>) {
        if let Some((value, effects)) = sequence.expressions.split_last() {
            let nested = std::mem::replace(&mut self.nested, true);
            for effect in effects {
                self.visit_expression(effect);
            }
            self.nested = nested;
            self.visit_expression(value);
        }
    }

    fn visit_mapper_statements<'a>(&mut self, statements: &[Statement<'a>]) {
        let mut previous = None;
        for statement in statements {
            if !previous.is_some_and(|prev| fresh_local_write(prev, statement)) {
                self.visit_statement(statement);
            }
            previous = Some(statement);
        }
    }

    fn forget_block_aliases(&mut self, statements: &[Statement<'_>]) {
        // Block-local aliases cannot receive writes after the join. Keep
        // mutations already recorded against their origins and all outer aliases.
        for statement in statements {
            if let Statement::VariableDeclaration(decl) = statement {
                if decl.kind == VariableDeclarationKind::Const {
                    for item in &decl.declarations {
                        if let Some(id) = item.id.get_binding_identifier() {
                            self.state
                                .element_aliases
                                .remove(&binding_offset(self.spans, id.span.start));
                        }
                    }
                }
            }
        }
    }

    // A caller flag can select an arm without being a valid mapped value.
    fn compound_guard(&self, test: &Expression<'_>) -> bool {
        let Expression::LogicalExpression(logical) = test.get_inner_expression() else {
            return false;
        };
        let Expression::StaticMemberExpression(member) = logical.left.get_inner_expression() else {
            return false;
        };
        logical.operator == oxc_ast::ast::LogicalOperator::And
            && self
                .identifier_binding(&member.object)
                .is_some_and(|id| self.proven_binding(&id))
            && self.identifier_binding(&logical.right).is_some_and(|id| {
                !self.mapper_parameters.contains(&id)
                    && self.collector.bounded_domains.sources.inputs.contains(&id)
            })
    }
}

// Adjacency rules out intervening escapes or replacement of the child.
// Require literal data on both sides so skipping the write loses no effects.
fn fresh_local_write(previous: &Statement<'_>, statement: &Statement<'_>) -> bool {
    let Statement::ExpressionStatement(expr) = statement else {
        return false;
    };
    let Expression::AssignmentExpression(write) = &expr.expression else {
        return false;
    };
    let AssignmentTarget::StaticMemberExpression(target) = &write.left else {
        return false;
    };
    let Expression::StaticMemberExpression(child) = &target.object else {
        return false;
    };
    let Expression::Identifier(root) = &child.object else {
        return false;
    };
    let Statement::VariableDeclaration(decl) = previous else {
        return false;
    };
    let [item] = decl.declarations.as_slice() else {
        return false;
    };
    let Some(Expression::ObjectExpression(object)) = &item.init else {
        return false;
    };
    let [oxc_ast::ast::ObjectPropertyKind::ObjectProperty(field)] = object.properties.as_slice()
    else {
        return false;
    };
    decl.kind == VariableDeclarationKind::Const
        && item
            .id
            .get_binding_identifier()
            .is_some_and(|id| id.name == root.name)
        && !field.key.is_computed()
        && child.property.name != "__proto__"
        && field
            .key
            .static_name()
            .is_some_and(|key| key.as_str() == Some(child.property.name.as_str()))
        && literal_record(&field.value)
        && matches!(&field.value, Expression::ObjectExpression(child_object)
            if child_object.properties.iter().any(|property| matches!(property,
                oxc_ast::ast::ObjectPropertyKind::ObjectProperty(data)
                    if data.key.static_name().is_some_and(|key| key.as_str() == Some(target.property.name.as_str()))
                        && target.property.name != "__proto__")))
        && write.operator == oxc_ast::ast::AssignmentOperator::Assign
        && scalar_overwrite(&write.right)
}
