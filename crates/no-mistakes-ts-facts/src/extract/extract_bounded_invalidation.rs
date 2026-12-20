impl ImportCollector {
    fn invalidate_bounded_name(&mut self, name: &str, container_only: bool) {
        if self.bounded_domains.values.is_empty() {
            return;
        }
        let name = name.split_once('.').map_or(name, |(root, _)| root);
        for (depth, scope) in self.lexical_scope_ids.iter().enumerate().rev() {
            if let Some(value) = self
                .bounded_domains
                .values
                .get_mut(scope)
                .and_then(|values| values.get_mut(name))
            {
                if let Some(origin) = self
                    .bounded_domains
                    .array_origins
                    .get(scope)
                    .and_then(|origins| origins.get(name))
                {
                    self.bounded_domains.invalidated_arrays.insert(*origin);
                }
                if !container_only
                    || !matches!(value, BoundedValue::Number(_) | BoundedValue::Clamped(_))
                {
                    *value = BoundedValue::Unknown;
                }
                return;
            }
            if self.local_stack[depth].contains(name) {
                return;
            }
        }
    }
    fn invalidate_bounded_expression(&mut self, expression: &Expression<'_>) {
        if self.bounded_domains.values.is_empty() {
            return;
        }
        for name in exposed_bindings(expression, false) {
            self.invalidate_bounded_name(&name, true);
        }
    }
    fn invalidate_bounded_call(&mut self, call: &CallExpression<'_>) {
        if self.bounded_domains.values.is_empty() {
            return;
        }
        let callee = simple_callee_name(&call.callee);
        if callee.as_deref() == Some("eval") {
            for scope in &self.lexical_scope_ids {
                if let Some(values) = self.bounded_domains.values.get_mut(scope) {
                    for value in values.values_mut() {
                        if !matches!(value, BoundedValue::Number(_) | BoundedValue::Clamped(_)) {
                            *value = BoundedValue::Unknown;
                        }
                    }
                }
            }
        }
        let object_read = self.builtin_bounded_object()
            && matches!(
                callee.as_deref(),
                Some("Object.entries" | "Object.keys" | "Object.values")
            )
            && call.arguments.len() == 1;
        let iteration = callee
            .as_ref()
            .and_then(|name| name.rsplit_once('.'))
            .is_some_and(|(_, method)| {
                matches!(
                    method,
                    "map" | "flatMap" | "forEach" | "filter" | "some" | "every" | "reduce" | "find"
                )
            });
        let hidden_source = iteration
            && call
                .arguments
                .first()
                .and_then(Argument::as_expression)
                .is_some_and(bounded_callback_hides_source);
        if !(self.bounded_array_read(call) || hidden_source) {
            self.invalidate_bounded_callee(&call.callee);
        }
        if object_read {
            return;
        }
        self.invalidate_bounded_arguments(&call.arguments);
    }
    fn bounded_array_read(&self, call: &CallExpression<'_>) -> bool {
        let Some((name, method)) = self.bounded_array_method(call) else {
            return false;
        };
        match method {
            "slice" | "toSorted" => true,
            "includes" => matches!(self.bounded_value(name), Some(BoundedValue::FreshArray | BoundedValue::MutableArray(_)))
                && matches!(call.arguments.as_slice(), [arg] if arg.as_expression().is_some()),
            _ => false,
        }
    }
    fn invalidate_bounded_callee(&mut self, callee: &Expression<'_>) {
        if self.bounded_domains.values.is_empty() {
            return;
        }
        let receiver = match callee {
            Expression::StaticMemberExpression(member) => Some(&member.object),
            Expression::ComputedMemberExpression(member) => Some(&member.object),
            _ => None,
        };
        if let Some(name) = receiver.and_then(simple_callee_name) {
            self.invalidate_bounded_name(&name, true);
        }
    }
    fn invalidate_bounded_arguments(&mut self, arguments: &[Argument<'_>]) {
        if self.bounded_domains.values.is_empty() {
            return;
        }
        for argument in arguments {
            match argument {
                Argument::SpreadElement(spread) => {
                    self.invalidate_bounded_expression(&spread.argument);
                }
                argument => {
                    if let Some(expression) = argument.as_expression() {
                        self.invalidate_bounded_expression(expression);
                    }
                }
            }
        }
    }
}

fn exposed_bindings(expression: &Expression<'_>, chunk: bool) -> FxHashSet<String> {
    #[derive(Default)]
    struct Names {
        names: FxHashSet<String>,
        chunk: bool,
    }
    impl<'a> Visit<'a> for Names {
        fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
            self.names.insert(identifier.name.to_string());
        }
        fn visit_expression(&mut self, expression: &Expression<'a>) {
            // Binary results cannot retain an array. CursorGuards visits calls and writes separately.
            if self.chunk && matches!(expression, Expression::BinaryExpression(_)) {
                return;
            }
            let params = match expression {
                // Plain assignment exposes the RHS alone. CursorGuards checks the write.
                Expression::AssignmentExpression(a) if self.chunk
                    && a.operator == oxc_ast::ast::AssignmentOperator::Assign
                    && matches!(a.left, AssignmentTarget::AssignmentTargetIdentifier(_)) =>
                    return self.visit_expression(&a.right),
                Expression::ArrowFunctionExpression(f) if self.chunk => &f.params,
                Expression::FunctionExpression(f) if self.chunk => &f.params,
                _ => return walk::walk_expression(self, expression),
            };
            let outer = std::mem::take(&mut self.names);
            walk::walk_expression(self, expression);
            restore_outer_escapes(&mut self.names, params, outer);
        }
        fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
            self.member(&member.object, Some(member.property.name.as_str()));
        }
        fn visit_computed_member_expression(&mut self, member: &ComputedMemberExpression<'a>) {
            self.member(&member.object, computed_chunk_key(member).as_deref());
        }
        fn visit_object_property_kind(&mut self, property: &oxc_ast::ast::ObjectPropertyKind<'a>) {
            match property {
                oxc_ast::ast::ObjectPropertyKind::SpreadProperty(s) if self.chunk => self.member(&s.argument, None),
                _ => walk::walk_object_property_kind(self, property),
            }
        }
        fn visit_spread_element(&mut self, spread: &oxc_ast::ast::SpreadElement<'a>) {
            if !self.chunk || !direct_spread(spread) {
                self.visit_expression(&spread.argument);
            }
        }
    }
    impl Names {
        fn member(&mut self, object: &Expression<'_>, key: Option<&str>) {
            if self.chunk
                && !chunk_member_paths(object, key.unwrap_or("*"), &mut self.names)
            {
                self.selection(object);
            }
        }
        fn selection(&mut self, object: &Expression<'_>) {
            // Select from each possible receiver. Only containers can retain the source.
            let object = object.get_inner_expression();
            if let Some((left, right)) = chunk_alternatives(object) {
                self.selection(left);
                self.selection(right);
            } else if !matches!(object, Expression::Identifier(_)) {
                self.visit_expression(object);
            }
        }
    }
    let mut names = Names { chunk, ..Default::default() };
    names.visit_expression(expression);
    names.names
}
