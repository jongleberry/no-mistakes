type HiddenChunkBindings<'a> = Vec<(&'a str, Option<ChunkBinding>, Option<MutableChunkBinding>)>;

impl<'a> ChunkCalls<'_, 'a> {
    fn visit_chunk_block(&mut self, block: &BlockStatement<'a>) {
        let mut hidden = Vec::new();
        for statement in &block.body {
            self.hide_chunk_bindings(statement, &mut hidden);
            self.visit_chunk_statement(statement, Some(block.span));
        }
        self.restore_chunk_bindings(hidden);
    }

    fn visit_chunk_switch(&mut self, statement: &oxc_ast::ast::SwitchStatement<'a>) {
        self.visit_expression(&statement.discriminant);
        let mut hidden = Vec::new();
        for consequent in statement.cases.iter().flat_map(|case| &case.consequent) {
            self.hide_chunk_bindings(consequent, &mut hidden);
        }
        // Cases can be entered directly or through fallthrough. Retain possible
        // writes and escapes, but require a proof before entering or after leaving.
        let offsets_before_cases = self.offsets.len();
        for case in &statement.cases {
            if let Some(test) = &case.test {
                self.visit_expression(test);
            }
            for consequent in &case.consequent {
                self.visit_chunk_statement(consequent, None);
            }
        }
        self.offsets.truncate(offsets_before_cases);
        self.restore_chunk_bindings(hidden);
    }

    fn hide_chunk_bindings(&mut self, statement: &Statement<'a>, hidden: &mut HiddenChunkBindings<'a>) {
        let Statement::VariableDeclaration(declaration) = statement else {
            return;
        };
        if declaration.kind == VariableDeclarationKind::Var {
            return;
        }
        for binding in &declaration.declarations {
            for identifier in binding.id.get_binding_identifiers() {
                let name = identifier.name.as_str();
                hidden.push((name, self.values.remove(name), self.mutable_items.remove(name)));
            }
        }
    }

    fn restore_chunk_bindings(&mut self, hidden: HiddenChunkBindings<'a>) {
        for (name, value, mutable) in hidden.into_iter().rev() {
            self.values.remove(name);
            self.mutable_items.remove(name);
            self.values.extend(value.map(|binding| (name, binding)));
            self.mutable_items.extend(mutable.map(|declaration| (name, declaration)));
        }
    }

    fn visit_chunk_statement(&mut self, statement: &Statement<'a>, block: Option<oxc_span::Span>) {
        match statement {
            Statement::VariableDeclaration(declaration) => {
                let function_scoped = declaration.kind == VariableDeclarationKind::Var;
                for binding in &declaration.declarations {
                    self.visit_variable_declarator(binding);
                    if binding.id.get_binding_identifier().is_none() {
                        self.remember_chunk_destructuring(binding, function_scoped);
                    } else if declaration.kind == VariableDeclarationKind::Const {
                        self.remember_binding(binding);
                    } else {
                        self.remember_mutable_item(binding, function_scoped, block.map(|span| span.start));
                    }
                }
            }
            Statement::ExpressionStatement(statement) => {
                if let Expression::AssignmentExpression(assignment) = &statement.expression {
                    self.visit_chunk_assignment(assignment, block);
                } else {
                    self.visit_expression(&statement.expression);
                }
            }
            _ => self.visit_statement(statement),
        }
    }
}

impl<'a> ChunkCalls<'_, 'a> {
    fn read_only_map_result(&self, call: &CallExpression<'_>) -> Option<ChunkValue> {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return None;
        };
        let [argument] = call.arguments.as_slice() else {
            return None;
        };
        if call.optional || member.optional || member.property.name != "map" {
            return None;
        }
        let mapper = argument.as_expression()?;
        if !bounded_callback_hides_source(mapper) {
            return None;
        }
        if self.argument(&member.object) != ChunkValue::Batch {
            return None;
        }
        mapper_value(mapper, self.collector, &self.values)
    }

    fn visit_chunk_assignment(
        &mut self,
        assignment: &AssignmentExpression<'a>,
        statement_block: Option<oxc_span::Span>,
    ) {
        // Destructuring evaluates the RHS before any target keys or defaults.
        if matches!(assignment.left, AssignmentTarget::ArrayAssignmentTarget(_) | AssignmentTarget::ObjectAssignmentTarget(_)) {
            self.visit_expression(&assignment.right);
            if !supplied_chunk_literal(&assignment.left, &assignment.right) {
                self.visit_assignment_target(&assignment.left);
            }
        } else {
            walk::walk_assignment_expression(self, assignment);
        }
        crate::hooks::record_work("ts_facts.chunk_assignments", 1);
        self.track_mutable_assignment(assignment, statement_block);
        self.invalidate_references(&assignment.right, false);
    }
}

// Only elide a target walk when its sole effect would be an unreachable default.
// Spreads, duplicate keys and computed targets need the conservative walk.
fn supplied_chunk_literal(target: &AssignmentTarget<'_>, rhs: &Expression<'_>) -> bool {
    use oxc_ast::ast::{AssignmentTargetMaybeDefault, AssignmentTargetProperty, ObjectPropertyKind};
    match (target, rhs.get_inner_expression()) {
        (AssignmentTarget::ArrayAssignmentTarget(pattern), Expression::ArrayExpression(array)) => {
            pattern.rest.is_none() && pattern.elements.len() == 1 && array.elements.len() == 1
                && matches!(pattern.elements[0].as_assignment_target_maybe_default(),
                    Some(AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(default))
                        if matches!(default.binding, AssignmentTarget::AssignmentTargetIdentifier(_)))
                && array.elements[0].as_expression().is_some_and(scalar_overwrite)
        }
        (AssignmentTarget::ObjectAssignmentTarget(pattern), Expression::ObjectExpression(object)) => {
            pattern.rest.is_none() && matches!((pattern.properties.as_slice(), object.properties.as_slice()),
                ([AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(target)],
                 [ObjectPropertyKind::ObjectProperty(field)])
                    if target.init.is_some() && !field.key.is_computed()
                        && target.binding.name != "__proto__"
                        && field.key.static_name().is_some_and(|key| key.as_str() == Some(target.binding.name.as_str()))
                        && scalar_overwrite(&field.value))
        }
        _ => false,
    }
}

impl ChunkCalls<'_, '_> {
    // A record of scalar projections retains item provenance but no mutable batch.
    fn invalidate_default(&mut self, init: &Expression<'_>) {
        if matches!(init.get_inner_expression(), Expression::ObjectExpression(object)
            if object.properties.iter().all(|field| matches!(field,
                oxc_ast::ast::ObjectPropertyKind::ObjectProperty(property)
                    if !property.key.is_computed() && self.scalar_projection(&property.value))))
        {
            let mut origins = FxHashSet::default();
            self.retained_origins(init, false, &mut origins);
            self.invalidated.extend(origins);
        } else {
            self.invalidate_references(init, false);
        }
    }

    fn scalar_projection(&self, value: &Expression<'_>) -> bool {
        scalar_overwrite(value) || matches!(value.get_inner_expression(), Expression::ComputedMemberExpression(member)
            if matches!(member.expression.get_inner_expression(), Expression::NumericLiteral(_))
                && self.alias_binding(&member.object).is_some_and(|binding| binding.scalar_elements))
    }
}

impl ChunkCalls<'_, '_> {
    // The root visitor skips member writes. Require every leaf to be a known
    // local before relying on it to propagate the default's item provenance.
    fn local_default_target(&self, target: &AssignmentTarget<'_>) -> bool {
        use oxc_ast::ast::AssignmentTargetProperty::{AssignmentTargetPropertyIdentifier, AssignmentTargetPropertyProperty};
        let local = |id: &IdentifierReference<'_>| self.mutable_items.contains_key(id.name.as_str());
        match target {
            AssignmentTarget::AssignmentTargetIdentifier(id) => local(id),
            AssignmentTarget::ObjectAssignmentTarget(object) => {
                object.rest.is_none() && !object.properties.is_empty()
                    && object.properties.iter().all(|property| match property {
                        AssignmentTargetPropertyIdentifier(p) => p.init.is_none() && local(&p.binding),
                        AssignmentTargetPropertyProperty(p) => !p.name.is_computed()
                            && p.binding.as_assignment_target().is_some_and(|t| self.local_default_target(t)),
                    })
            }
            AssignmentTarget::ArrayAssignmentTarget(array) => {
                array.rest.is_none() && !array.elements.is_empty() && array.elements.iter().all(|e| {
                    e.as_assignment_target_maybe_default().and_then(|t| t.as_assignment_target())
                        .is_some_and(|t| self.local_default_target(t))
                })
            }
            _ => false,
        }
    }
}
