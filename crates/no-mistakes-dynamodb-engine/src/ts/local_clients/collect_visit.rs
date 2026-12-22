impl<'a> Visit<'a> for Collector<'_> {
    fn visit_ts_type(&mut self, _: &TSType<'a>) {}
    fn visit_ts_type_alias_declaration(&mut self, decl: &TSTypeAliasDeclaration<'a>) {
        self.types.add_shadow(decl.id.name.as_str());
    }
    fn visit_ts_interface_declaration(&mut self, decl: &TSInterfaceDeclaration<'a>) {
        self.types.add_shadow(decl.id.name.as_str());
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        if let Some(id) = &class.id {
            self.types.add_shadow(id.name.as_str());
        }
        self.collect_class_decl(class);
        self.class_ctx_stack.push((class.span.start, false));
        walk::walk_class(self, class);
        self.class_ctx_stack.pop();
    }

    fn visit_method_definition(&mut self, method: &MethodDefinition<'a>) {
        self.with_class_static(method.r#static, |this| walk::walk_method_definition(this, method));
    }
    fn visit_property_definition(&mut self, prop: &PropertyDefinition<'a>) {
        self.with_class_static(prop.r#static, |this| walk::walk_property_definition(this, prop));
    }
    fn visit_static_block(&mut self, block: &StaticBlock<'a>) {
        self.with_class_static(true, |this| walk::walk_static_block(this, block));
    }

    fn visit_block_statement(&mut self, stmt: &oxc_ast::ast::BlockStatement<'a>) {
        self.types.push_scope();
        self.local_assign_ir.push(FxHashMap::default());
        walk::walk_block_statement(self, stmt);
        self.local_assign_ir.pop();
        self.types.pop_scope();
    }

    fn visit_ts_as_expression(&mut self, expr: &TSAsExpression<'a>) {
        self.record_cast_use(expr.span.start, &expr.type_annotation, &expr.expression);
        walk::walk_ts_as_expression(self, expr);
    }
    fn visit_ts_satisfies_expression(&mut self, expr: &TSSatisfiesExpression<'a>) {
        self.record_cast_use(expr.span.start, &expr.type_annotation, &expr.expression);
        walk::walk_ts_satisfies_expression(self, expr);
    }
    fn visit_ts_type_assertion(&mut self, expr: &TSTypeAssertion<'a>) {
        self.record_cast_use(expr.span.start, &expr.type_annotation, &expr.expression);
        walk::walk_ts_type_assertion(self, expr);
    }
    fn visit_with_statement(&mut self, stmt: &WithStatement<'a>) {
        self.has_eval_or_with = true;
        walk::walk_with_statement(self, stmt);
    }

    fn visit_function(&mut self, func: &Function<'a>, flags: ScopeFlags) {
        let id_bid = func.id.as_ref().map(|id| self.record_decl(id.span.start));
        self.types.push_scope();
        if let (Some(bid), true) = (id_bid, func.is_declaration()) {
            self.record_fn_decl(bid, func);
        } else {
            self.record_param_type_hints(&func.params);
        }
        let fn_id = self.next_fn_id;
        self.next_fn_id += 1;
        self.fn_stack.push(fn_id);
        self.local_assign_ir.push(FxHashMap::default());
        walk::walk_function(self, func, flags);
        self.local_assign_ir.pop();
        self.fn_stack.pop();
        self.types.pop_scope();
    }

    fn visit_arrow_function_expression(&mut self, arrow: &oxc_ast::ast::ArrowFunctionExpression<'a>) {
        self.types.push_scope();
        self.record_param_type_hints(&arrow.params);
        let fn_id = self.next_fn_id;
        self.next_fn_id += 1;
        self.fn_stack.push(fn_id);
        self.local_assign_ir.push(FxHashMap::default());
        walk::walk_arrow_function_expression(self, arrow);
        self.local_assign_ir.pop();
        self.fn_stack.pop();
        self.types.pop_scope();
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
    fn visit_static_member_expression(&mut self, m: &oxc_ast::ast::StaticMemberExpression<'a>) {
        if !self.in_write_target {
            self.mark_obj_safe_id(&m.object);
            if m.property.name == "size" { self.mark_map_safe_id(&m.object); }
        }
        walk::walk_static_member_expression(self, m);
    }
    fn visit_computed_member_expression(&mut self, m: &oxc_ast::ast::ComputedMemberExpression<'a>) {
        if !self.in_write_target { self.mark_obj_safe_id(&m.object); }
        walk::walk_computed_member_expression(self, m);
    }
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if matches!(unwrap_keep_non_null(&call.callee), Expression::Identifier(id) if id.name == "eval" && is_global_id(id, self.bindings)) {
            self.has_eval_or_with = true;
        }
        self.record_call_member(call);
        self.record_call_evidence(call);
        walk::walk_call_expression(self, call);
    }
    fn visit_binary_expression(&mut self, expr: &BinaryExpression<'a>) {
        if expr.operator == BinaryOperator::In {
            self.mark_obj_safe_id(&expr.right);
        } else if expr.operator == BinaryOperator::Instanceof
            && super::is_sdk_client_class(&expr.right, self.imports, self.bindings)
        {
            self.record_client_use_expr(&expr.left);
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
        self.record_for_of_map_iter(stmt);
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
        if let Some(id_start) = unwrapped_assign_id(target) { self.mark_write(id_start); }
        self.record_untracked_private_write(target);
        walk::walk_assignment_target(self, target);
    }
    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        if let Some(id_start) = unwrapped_simple_assign_id(target) { self.mark_write(id_start); }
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
        if let Some(&bid) = self.bindings.get(&id.span.start) { self.ref_spans.push((id.span.start, bid)); }
    }
}
include!("collect_writes.rs");
