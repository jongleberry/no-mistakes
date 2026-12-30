#[derive(Clone)]
struct ProvenanceState {
    parameters: FxHashSet<u32>,
    derived: FxHashSet<u32>,
    element_aliases: FxHashMap<u32, u32>,
    mutated_elements: FxHashSet<u32>,
}

impl MapperReads<'_, '_> {
    fn tracked_origin(&self, binding: u32) -> Option<u32> {
        (self.state.parameters.contains(&binding)
            || self.state.derived.contains(&binding)
            || self.state.element_aliases.contains_key(&binding))
        .then(|| self.element_origin(binding))
    }

    fn assignment_origin(&self, value: &Expression<'_>) -> Option<u32> {
        // A shallow spread creates a distinct receiver but shares its children.
        if let Expression::ObjectExpression(object) = value.get_inner_expression() {
            if let [oxc_ast::ast::ObjectPropertyKind::SpreadProperty(spread)] = object.properties.as_slice() {
                return self.identifier_binding(&spread.argument)
                    .filter(|id| self.proven_binding(id)).map(|_| object.span.start);
            }
        }
        self.identifier_binding(value).and_then(|binding| self.tracked_origin(binding))
    }

    fn handle_assignment(&mut self, assignment: &AssignmentExpression<'_>) {
        if !self.nested && assignment.operator == oxc_ast::ast::AssignmentOperator::Assign {
            if let oxc_ast::ast::AssignmentTarget::AssignmentTargetIdentifier(target) =
                &assignment.left
            {
                let source_origin = self.assignment_origin(&assignment.right);
                let derived = self.eval_assigned_value(&assignment.right);
                self.update_assigned_binding(target.span.start, derived, source_origin);
                self.parameter |= derived;
                return;
            }
        }
        self.visit_expression(&assignment.right);
        if let Some((root, true)) = chunk_assignment_root(&assignment.left) {
            let direct = match &assignment.left {
                AssignmentTarget::StaticMemberExpression(m) => self.identifier_binding(&m.object),
                AssignmentTarget::ComputedMemberExpression(m) => self.identifier_binding(&m.object),
                _ => None,
            };
            if direct.is_none() {
                // A shallow copy shares children. Retain the invalidation even
                // when evaluating a nested expression with temporary return flags.
                self.state.mutated_elements.extend(self.state.parameters.iter().copied());
                self.state.mutated_elements.extend(self.state.element_aliases.values().copied());
                self.state.mutated_elements.extend(self.state.derived.iter().copied());
            }
            let binding = binding_offset(self.spans, root.span.start);
            if let Some(origin) = self.tracked_origin(binding) {
                self.state.mutated_elements.insert(origin);
            }
        }
        extract_value_flow::root_targets::for_each_root(&assignment.left, |_, offset| {
            self.invalidate_parameter(offset);
        });
        walk::walk_assignment_target(self, &assignment.left);
    }

    fn eval_assigned_value(&mut self, expr: &Expression<'_>) -> bool {
        let prev_parameter = self.parameter;
        let prev_supported = std::mem::replace(&mut self.supported_returns, true);
        let prev_param_return = std::mem::replace(&mut self.parameter_return, false);
        let prev_fallback = std::mem::replace(&mut self.literal_fallback, false);
        self.record_return(Some(expr));
        let derived = self.supported_returns && self.parameter_return;
        self.parameter = prev_parameter;
        self.supported_returns = prev_supported;
        self.parameter_return = prev_param_return;
        self.literal_fallback = prev_fallback;
        derived
    }

    fn update_assigned_binding(&mut self, offset: u32, derived: bool, source_origin: Option<u32>) {
        let Some(&binding) = self.spans.get(&offset) else {
            return;
        };
        self.state.element_aliases.remove(&binding);
        if let Some(origin) = source_origin {
            self.state.element_aliases.insert(binding, origin);
        }
        self.literal_bindings.retain(|b| *b != binding);
        self.state.parameters.remove(&binding);
        if derived && self.mapper_parameters.contains(&binding) {
            self.state.derived.insert(binding);
        } else {
            self.state.derived.remove(&binding);
        }
    }

    fn visit_guarded_branches<T>(
        &mut self,
        test: &Expression<'_>,
        consequent: &T,
        alternate: Option<&T>,
        mut visit: impl FnMut(&mut Self, &T),
        exits: impl Fn(&T) -> bool,
    ) -> bool {
        self.parameter = false;
        self.visit_expression(test);
        let guarded = self.parameter;
        let fallback = self.literal_fallback;
        self.literal_fallback |= self.parameter;
        let equality = self.literal_equality(test);
        let saved_literals = self.literal_bindings.clone();
        let before = self.state.clone();

        self.literal_bindings.extend(
            equality
                .filter(|(_, equal)| *equal)
                .map(|(binding, _)| binding),
        );
        visit(self, consequent);
        let cons_state = self.state.clone();
        let cons_literals = self.literal_bindings.clone();
        let cons_exits = exits(consequent);

        self.state = before.clone();
        self.literal_bindings = saved_literals.clone();
        let (alt_state, alt_literals, alt_exits) = if let Some(arm) = alternate {
            self.literal_bindings.extend(
                equality
                    .filter(|(_, equal)| !*equal)
                    .map(|(binding, _)| binding),
            );
            visit(self, arm);
            (self.state.clone(), self.literal_bindings.clone(), exits(arm))
        } else {
            (before, saved_literals.clone(), false)
        };

        self.state = match (cons_exits, alt_exits) {
            (true, false) => alt_state,
            (false, true) => cons_state,
            _ => join_provenance(&cons_state, &alt_state),
        };
        self.literal_bindings = saved_literals
            .into_iter()
            .filter(|b| match (cons_exits, alt_exits) {
                (true, false) => alt_literals.contains(b),
                (false, true) => cons_literals.contains(b),
                _ => cons_literals.contains(b) && alt_literals.contains(b),
            })
            .collect();
        self.literal_fallback = fallback;
        guarded
    }
}

fn join_provenance(left: &ProvenanceState, right: &ProvenanceState) -> ProvenanceState {
    let parameters: FxHashSet<u32> = left
        .parameters
        .intersection(&right.parameters)
        .copied()
        .collect();
    let mut derived: FxHashSet<u32> = left.derived.intersection(&right.derived).copied().collect();
    derived.extend(left.parameters.intersection(&right.derived).copied());
    derived.extend(right.parameters.intersection(&left.derived).copied());
    let element_aliases = left
        .element_aliases
        .iter()
        .filter(|(k, v)| right.element_aliases.get(k) == Some(v))
        .map(|(&k, &v)| (k, v))
        .collect();
    let mut mutated_elements = left.mutated_elements.clone();
    mutated_elements.extend(&right.mutated_elements);
    // Losing an alias edge must not make either possible receiver safe again.
    for (&binding, &origin) in left.element_aliases.iter().chain(&right.element_aliases) {
        if left.element_aliases.get(&binding) != right.element_aliases.get(&binding) {
            mutated_elements.extend([binding, origin]);
        }
    }
    ProvenanceState {
        parameters,
        derived,
        element_aliases,
        mutated_elements,
    }
}

// Only a return or throw discards the branch's writes. A break or continue
// still carries them to code in the mapper after the loop.
fn statement_always_exits(statement: &Statement<'_>) -> bool {
    match statement {
        Statement::ReturnStatement(_) | Statement::ThrowStatement(_) => true,
        Statement::BlockStatement(block) => block.body.iter().any(statement_always_exits),
        Statement::IfStatement(branch) => branch.alternate.as_ref().is_some_and(|alt| {
            statement_always_exits(&branch.consequent) && statement_always_exits(alt)
        }),
        _ => false,
    }
}
