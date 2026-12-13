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

    fn handle_conditional<'a>(&mut self, branch: &oxc_ast::ast::ConditionalExpression<'a>) {
        let prev = self.parameter;
        self.parameter = false;
        self.visit_expression(&branch.test);
        let guarded = self.parameter;
        let before = self.state.clone();
        self.parameter = false;
        self.visit_expression(&branch.consequent);
        let cons_param = self.parameter;
        let cons = self.state.clone();
        self.state = before;
        self.parameter = false;
        self.visit_expression(&branch.alternate);
        let alt_param = self.parameter;
        self.state = join_provenance(&cons, &self.state);
        let cons_expr = branch.consequent.get_inner_expression();
        let alt_expr = branch.alternate.get_inner_expression();
        let cons_ok = cons_param || (guarded && self.scalar_fallback(cons_expr));
        let alt_ok = alt_param || (guarded && self.scalar_fallback(alt_expr));
        let varied = cons_param || alt_param || distinct_scalar_results(cons_expr, alt_expr);
        self.parameter = prev || (cons_ok && alt_ok && varied);
    }

    fn handle_assignment<'a>(&mut self, assignment: &AssignmentExpression<'a>) {
        if !self.nested && assignment.operator == oxc_ast::ast::AssignmentOperator::Assign {
            if let oxc_ast::ast::AssignmentTarget::AssignmentTargetIdentifier(target) =
                &assignment.left
            {
                let source_origin = self
                    .identifier_binding(&assignment.right)
                    .and_then(|binding| self.tracked_origin(binding));
                let derived = self.eval_assigned_value(&assignment.right);
                self.update_assigned_binding(target.span.start, derived, source_origin);
                self.parameter |= derived;
                return;
            }
        }
        self.visit_expression(&assignment.right);
        if let Some((root, true)) = chunk_assignment_root(&assignment.left) {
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
    ProvenanceState {
        parameters,
        derived,
        element_aliases,
        mutated_elements,
    }
}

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
