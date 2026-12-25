impl ImportCollector {
    fn push_table_call(
        &mut self,
        (offset, label, construct, is_callback): (u32, String, String, bool),
        callee: ValueExpression,
        possible_data: bool,
    ) {
        let call = PerItemCall {
            offset,
            line: import_line_at(&self.line_starts, offset as usize),
            callee: label,
            caller_id: self.current_function_id(),
            construct,
            is_callback,
            capped_cursor_page_read: self.capped_cursor_calls.contains(&offset),
            keyset_page_read: false,
            bounded_batch: false,
        };
        let function = self.current_function();
        self.table_calls.facts.calls.push(PerItemTableCall {
            call,
            caller: function,
            callee,
            possible_data,
        });
    }

    /// `require("pg")`, wherever the call stands.
    fn record_table_require(&mut self, call: &CallExpression<'_>) {
        let global = is_require_callee(call.callee.get_inner_expression())
            && self.global_require_available();
        if !global
            && !created_require_kind(self, &call.callee)
                .is_some_and(|(kind, _)| kind == ImportKind::Require)
        {
            return;
        }
        let specifier = call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .and_then(static_import_specifier);
        if let Some(specifier) = specifier {
            self.table_calls
                .facts
                .required
                .insert((call.span.start, call.span.end), specifier);
        }
    }

    /// `import pg = require("pg")`, which no import binding holds.
    fn record_table_import_equals(
        &mut self,
        declaration: &oxc_ast::ast::TSImportEqualsDeclaration<'_>,
    ) {
        let oxc_ast::ast::TSModuleReference::ExternalModuleReference(reference) =
            &declaration.module_reference
        else {
            return;
        };
        if self.collects_table_calls() && !declaration.import_kind.is_type() {
            self.table_calls.facts.import_equals.insert(
                declaration.id.name.to_string(),
                crate::ast::js_literal(&reference.expression).into_owned(),
            );
        }
    }

    /// `log.level = "debug"` puts no function on `log`.
    fn record_table_data_write(&mut self, assignment: &AssignmentExpression<'_>) {
        if !self.collects_table_calls() {
            return;
        }
        if self.is_plain_write_value(&assignment.right, 0)
            || !(assignment.operator.is_assign() || assignment.operator.is_logical())
        {
            self.table_calls
                .facts
                .data_writes
                .insert(assignment.span.start);
        }
        self.record_table_alias_assignment(assignment);
    }

    /// `let load; load = loaders[kind];`
    fn record_table_alias_assignment(&mut self, assignment: &AssignmentExpression<'_>) {
        let AssignmentTarget::AssignmentTargetIdentifier(id) = &assignment.left else {
            return;
        };
        let Some(scope) = self.callee_binding_scope(id.name.as_str()) else {
            return;
        };
        let rhs = self.table_callee(&assignment.right);
        let name = id.name.as_str();
        let existing = self
            .table_calls
            .aliases
            .get_mut(&scope)
            .and_then(|map| map.remove(name));
        if let Some(existing) = existing {
            let other = rhs.unwrap_or_else(|| self.value_expression(&assignment.right));
            let combined = ValueExpression::Either(
                std::sync::Arc::new(existing),
                std::sync::Arc::new(other),
            );
            self.table_calls
                .aliases
                .entry(scope)
                .or_default()
                .insert(name.to_string(), combined);
        } else if let Some(callee) = rhs {
            self.table_calls
                .aliases
                .entry(scope)
                .or_default()
                .insert(name.to_string(), callee);
        }
    }

    /// A value that is no function and holds none, whatever runs.
    fn is_plain_data(&self, value: &Expression<'_>) -> bool {
        match crate::syntax_helpers::unwrap_ts_wrappers(value) {
            Expression::TemplateLiteral(_)
            | Expression::UnaryExpression(_)
            | Expression::BinaryExpression(_) => true,
            Expression::LogicalExpression(logical) => {
                self.is_plain_data(&logical.left) && self.is_plain_data(&logical.right)
            }
            Expression::ConditionalExpression(value) => {
                self.is_plain_data(&value.consequent) && self.is_plain_data(&value.alternate)
            }
            // `process.env.LOG_LEVEL`
            Expression::StaticMemberExpression(member) => {
                matches!(
                    crate::syntax_helpers::unwrap_ts_wrappers(&member.object),
                    Expression::StaticMemberExpression(env)
                        if env.property.name == "env"
                            && self.unbound_name(&env.object) == Some("process")
                )
            }
            Expression::Identifier(id)
                if id.name == "undefined" && self.unbound_name(value) == Some("undefined") =>
            {
                true
            }
            literal => literal.is_literal(),
        }
    }

    /// Plain data including object/array literals and empty platform containers
    /// (`new Set()`, `new Map()`, `new Date()`, `new URLSearchParams()`).
    fn is_plain_write_value(&self, value: &Expression<'_>, depth: u8) -> bool {
        if self.is_plain_data(value) {
            return true;
        }
        if depth >= 4 {
            return false;
        }
        match crate::syntax_helpers::unwrap_ts_wrappers(value) {
            Expression::ArrayExpression(array) => array.elements.iter().all(|element| {
                element
                    .as_expression()
                    .is_some_and(|expr| self.is_plain_write_value(expr, depth + 1))
            }),
            Expression::ObjectExpression(object) => object.properties.iter().all(|prop| {
                matches!(
                    prop,
                    ObjectPropertyKind::ObjectProperty(prop)
                        if self.is_plain_write_value(&prop.value, depth + 1)
                )
            }),
            Expression::NewExpression(new) => {
                new.arguments.is_empty()
                    && matches!(
                        self.unbound_name(&new.callee),
                        Some("Set" | "Map" | "Date" | "URLSearchParams")
                    )
            }
            _ => false,
        }
    }
}
