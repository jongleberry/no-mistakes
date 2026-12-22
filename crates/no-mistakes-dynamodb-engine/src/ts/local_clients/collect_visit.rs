impl<'a> Visit<'a> for Collector<'_> {
    fn visit_ts_type(&mut self, _: &TSType<'a>) {}

    fn visit_with_statement(&mut self, stmt: &WithStatement<'a>) {
        self.has_eval_or_with = true;
        walk::walk_with_statement(self, stmt);
    }

    fn visit_function(&mut self, func: &Function<'a>, flags: ScopeFlags) {
        let id_bid = func.id.as_ref().map(|id| self.record_decl(id.span.start));
        if let (Some(bid), true) = (id_bid, func.is_declaration()) {
            let (linear_ret, return_exprs) = self.lower_factory_body(None, func.body.as_deref());
            self.factories.insert(
                bid,
                FactoryDecl {
                    is_async: func.r#async,
                    is_generator: func.generator,
                    linear_ret,
                    return_exprs,
                },
            );
        }
        let fn_id = self.next_fn_id;
        self.next_fn_id += 1;
        self.fn_stack.push(fn_id);
        walk::walk_function(self, func, flags);
        self.fn_stack.pop();
    }

    fn visit_arrow_function_expression(&mut self, arrow: &oxc_ast::ast::ArrowFunctionExpression<'a>) {
        let fn_id = self.next_fn_id;
        self.next_fn_id += 1;
        self.fn_stack.push(fn_id);
        walk::walk_arrow_function_expression(self, arrow);
        self.fn_stack.pop();
    }

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        let is_const = decl.kind.is_const();
        for d in &decl.declarations {
            self.visit_decl_with_kind(d, is_const);
        }
    }

    fn visit_export_declaration(&mut self, exp: &oxc_ast::ast::ExportDeclaration<'a>) {
        self.record_export_decl(exp);
        walk::walk_export_declaration(self, exp);
    }

    fn visit_export_named_declaration(&mut self, exp: &ExportNamedDeclaration<'a>) {
        if !exp.export_kind.is_type() {
            for spec in exp.specifiers.iter().filter(|s| !s.export_kind.is_type()) {
                if let oxc_ast::ast::ModuleExportName::IdentifierReference(id) = &spec.local {
                    self.exported.insert(self.bid(id.span.start));
                }
            }
        }
        walk::walk_export_named_declaration(self, exp);
    }

    fn visit_export_default_declaration(&mut self, exp: &ExportDefaultDeclaration<'a>) {
        if let ExportDefaultDeclarationKind::Identifier(id) = &exp.declaration {
            self.exported.insert(self.bid(id.span.start));
        }
        walk::walk_export_default_declaration(self, exp);
    }

    fn visit_expression_statement(&mut self, stmt: &ExpressionStatement<'a>) {
        self.mark_safe_set_chain(&stmt.expression);
        walk::walk_expression_statement(self, stmt);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let callee = unwrap_keep_non_null(&call.callee);
        if matches!(callee, Expression::Identifier(id) if id.name == "eval" && is_global_id(id, self.bindings)) {
            self.has_eval_or_with = true;
        }
        if let Expression::StaticMemberExpression(m) = callee {
            if let Expression::Identifier(id) = unwrap_keep_non_null(&m.object) {
                self.record_obj_method_call(id, Some(m.property.name.as_str().to_owned()));
            }
            let prop = m.property.name.as_str();
            if matches!(prop, "keys" | "hasOwn")
                && matches!(unwrap_keep_non_null(&m.object), Expression::Identifier(o)
                    if o.name == "Object" && is_global_id(o, self.bindings))
            {
                if let Some(arg) = call.arguments.first().and_then(Argument::as_expression) {
                    self.mark_obj_safe_id(arg);
                }
            } else if matches!(prop, "get" | "has" | "delete" | "clear" | "keys") && !self.in_write_target {
                self.mark_map_safe_id(&m.object);
            } else if prop == "set" {
                self.record_map_set(call);
            }
        } else if let Expression::ComputedMemberExpression(m) = callee {
            if let Expression::Identifier(id) = unwrap_keep_non_null(&m.object) {
                self.record_obj_method_call(id, static_member_key(&m.expression));
            }
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_static_member_expression(&mut self, m: &oxc_ast::ast::StaticMemberExpression<'a>) {
        if !self.in_write_target {
            self.mark_obj_safe_id(&m.object);
            if m.property.name == "size" {
                self.mark_map_safe_id(&m.object);
            }
        }
        walk::walk_static_member_expression(self, m);
    }

    fn visit_computed_member_expression(&mut self, m: &oxc_ast::ast::ComputedMemberExpression<'a>) {
        if !self.in_write_target {
            self.mark_obj_safe_id(&m.object);
        }
        walk::walk_computed_member_expression(self, m);
    }

    fn visit_binary_expression(&mut self, expr: &BinaryExpression<'a>) {
        if expr.operator == BinaryOperator::In {
            self.mark_obj_safe_id(&expr.right);
        }
        walk::walk_binary_expression(self, expr);
    }

    fn visit_for_in_statement(&mut self, stmt: &ForInStatement<'a>) {
        self.mark_obj_safe_id(&stmt.right);
        self.visit_expression(&stmt.right);
        self.walk_write_flag(stmt.left.as_assignment_target().is_some(), |this| {
            walk::walk_for_statement_left(this, &stmt.left);
        });
        self.visit_statement(&stmt.body);
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        self.visit_expression(&stmt.right);
        self.walk_write_flag(stmt.left.as_assignment_target().is_some(), |this| {
            walk::walk_for_statement_left(this, &stmt.left);
        });
        self.visit_statement(&stmt.body);
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        self.record_assignment_write(assign);
        self.walk_write_flag(true, |this| walk::walk_assignment_target(this, &assign.left));
        self.visit_expression(&assign.right);
    }

    fn visit_assignment_target(&mut self, target: &AssignmentTarget<'a>) {
        if let Some(id_start) = unwrapped_assign_id(target) {
            self.mark_write(id_start);
        }
        walk::walk_assignment_target(self, target);
    }

    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        if let Some(id_start) = unwrapped_simple_assign_id(target) {
            self.mark_write(id_start);
        }
        walk::walk_simple_assignment_target(self, target);
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        it: &oxc_ast::ast::AssignmentTargetPropertyIdentifier<'a>,
    ) {
        self.mark_write(it.binding.span.start);
        walk::walk_assignment_target_property_identifier(self, it);
    }

    fn visit_update_expression(&mut self, expr: &UpdateExpression<'a>) {
        self.walk_write_flag(true, |this| walk::walk_update_expression(this, expr));
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        if expr.operator == UnaryOperator::Delete {
            self.record_delete_write(&expr.argument);
            self.walk_write_flag(true, |this| walk::walk_unary_expression(this, expr));
            return;
        }
        walk::walk_unary_expression(self, expr);
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if let Some(&bid) = self.bindings.get(&id.span.start) {
            self.ref_spans.push((id.span.start, bid));
        }
    }
}

include!("collect_writes.rs");