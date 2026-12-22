impl Collector<'_> {
    fn walk_write_flag(&mut self, flag: bool, f: impl FnOnce(&mut Self)) {
        let prev = self.in_write_target;
        self.in_write_target = flag;
        f(self);
        self.in_write_target = prev;
    }

    fn reaching_ir_for_expr(&self, expr: &Expression<'_>) -> Option<(u32, ClientIr)> {
        let Expression::Identifier(id) = unwrap_keep_non_null(expr) else {
            return None;
        };
        let bid = *self.bindings.get(&id.span.start)?;
        for scope in self.local_assign_ir.iter().rev() {
            if let Some(ir) = scope.get(&bid) {
                return Some((bid, ir.clone()));
            }
        }
        None
    }

    fn invalidate_local_assign(&mut self, bid: u32) {
        for scope in &mut self.local_assign_ir {
            scope.remove(&bid);
        }
    }

    fn record_assignment_write(&mut self, assign: &AssignmentExpression<'_>) {
        let op = object_write_op(assign.operator);
        let ctx = self.current_class_ctx();
        let value =
            super::ir::lower_expr_in_class(&assign.right, self.imports, self.bindings, &self.types, ctx);
        let reaching = self.reaching_ir_for_expr(&assign.right);
        if let Some(id_start) = unwrapped_assign_id(&assign.left) {
            let bid = self.bid(id_start);
            if op != ObjectWriteOp::Unsafe {
                self.safe_assign_target_spans.insert(id_start);
            } else {
                self.has_unsafe_write.insert(bid);
            }
            self.invalidate_local_assign(bid);
            if op == ObjectWriteOp::Assign {
                if let Some(scope) = self.local_assign_ir.last_mut() {
                    scope.insert(bid, value.clone());
                }
            }
            self.assigned_values
                .entry(bid)
                .or_default()
                .push((value, reaching));
            let extra_returns = match unwrap_keep_non_null(&assign.right) {
                Expression::ArrowFunctionExpression(f) => {
                    self.lower_factory_body(f.body.as_expression(), f.body.as_function_body()).1
                }
                Expression::FunctionExpression(f) => {
                    self.lower_factory_body(None, f.body.as_deref()).1
                }
                _ => Vec::new(),
            };
            if !extra_returns.is_empty() {
                self.assigned_factory_returns
                    .entry(bid)
                    .or_default()
                    .extend(extra_returns);
            }
            return;
        }
        if self.record_class_field_write(&assign.left, &assign.right, op) {
            return;
        }
        match &assign.left {
            AssignmentTarget::StaticMemberExpression(m) => {
                if let Expression::Identifier(id) = unwrap_keep_non_null(&m.object) {
                    let prop = Some(m.property.name.as_str().to_owned());
                    self.record_obj_write(id, ObjectWrite { prop, value: Some(value), reaching, op });
                }
            }
            AssignmentTarget::ComputedMemberExpression(m) => {
                if let Expression::Identifier(id) = unwrap_keep_non_null(&m.object) {
                    let prop = static_member_key(&m.expression);
                    self.record_obj_write(id, ObjectWrite { prop, value: Some(value), reaching, op });
                }
            }
            _ => {}
        }
    }

    fn record_delete_write(&mut self, arg: &Expression<'_>) {
        match unwrap_keep_non_null(arg) {
            Expression::StaticMemberExpression(m) => {
                self.invalidate_class_ts_private(&m.object);
                if let Expression::Identifier(id) = unwrap_keep_non_null(&m.object) {
                    self.record_obj_write(
                        id,
                        ObjectWrite {
                            prop: Some(m.property.name.as_str().to_owned()),
                            value: None,
                            reaching: None,
                            op: ObjectWriteOp::Unsafe,
                        },
                    );
                }
            }
            Expression::ComputedMemberExpression(m) => {
                self.invalidate_class_ts_private(&m.object);
                if let Expression::Identifier(id) = unwrap_keep_non_null(&m.object) {
                    self.obj_safe_ref_spans.insert(id.span.start);
                    if let Some(&bid) = self.bindings.get(&id.span.start) {
                        self.objects
                            .entry(bid)
                            .or_insert_with(|| ObjectDecl {
                                is_const: false,
                                init_props: Vec::new(),
                                writes: Vec::new(),
                                has_bad_write: false,
                            })
                            .has_bad_write = true;
                    }
                }
            }
            _ => {}
        }
    }

    fn visit_decl_with_kind(&mut self, decl: &VariableDeclarator<'_>, is_const: bool) {
        for id in decl.id.get_binding_identifiers() {
            self.record_decl(id.span.start);
        }
        self.record_var_type_hints(decl);
        let ann = decl.type_annotation.as_ref().map(|a| &a.type_annotation);
        match (&decl.id, &decl.init) {
            (BindingPattern::BindingIdentifier(id), Some(init)) => {
                let bid = self.bid(id.span.start);
                self.record_init_candidate(bid, is_const, init, ann);
            }
            (BindingPattern::BindingIdentifier(id), None) => {
                let bid = self.bid(id.span.start);
                self.const_inits.insert(
                    bid,
                    ConstInit {
                        is_const: false,
                        alias_target: None,
                        value: ClientIr::Absence,
                    },
                );
            }
            (BindingPattern::ObjectPattern(obj), Some(init)) if obj.rest.is_none() => {
                self.mark_obj_safe_id(init);
            }
            _ => {}
        }
        walk::walk_variable_declarator(self, decl);
    }
}

fn object_write_op(op: oxc_syntax::operator::AssignmentOperator) -> ObjectWriteOp {
    use oxc_syntax::operator::AssignmentOperator;
    match op {
        AssignmentOperator::Assign => ObjectWriteOp::Assign,
        AssignmentOperator::LogicalNullish | AssignmentOperator::LogicalOr => {
            ObjectWriteOp::Coalesce
        }
        _ => ObjectWriteOp::Unsafe,
    }
}

fn unwrapped_assign_id(target: &AssignmentTarget<'_>) -> Option<u32> {
    match target {
        AssignmentTarget::AssignmentTargetIdentifier(id) => Some(id.span.start),
        AssignmentTarget::TSAsExpression(a) => unwrapped_expr_id(&a.expression),
        AssignmentTarget::TSSatisfiesExpression(s) => unwrapped_expr_id(&s.expression),
        AssignmentTarget::TSTypeAssertion(t) => unwrapped_expr_id(&t.expression),
        AssignmentTarget::TSNonNullExpression(n) => unwrapped_expr_id(&n.expression),
        _ => None,
    }
}

fn unwrapped_simple_assign_id(target: &SimpleAssignmentTarget<'_>) -> Option<u32> {
    match target {
        SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => Some(id.span.start),
        SimpleAssignmentTarget::TSAsExpression(a) => unwrapped_expr_id(&a.expression),
        SimpleAssignmentTarget::TSSatisfiesExpression(s) => unwrapped_expr_id(&s.expression),
        SimpleAssignmentTarget::TSTypeAssertion(t) => unwrapped_expr_id(&t.expression),
        SimpleAssignmentTarget::TSNonNullExpression(n) => unwrapped_expr_id(&n.expression),
        _ => None,
    }
}

fn unwrapped_expr_id(expr: &Expression<'_>) -> Option<u32> {
    match unwrap_keep_non_null(expr) {
        Expression::Identifier(id) => Some(id.span.start),
        Expression::TSNonNullExpression(n) => unwrapped_expr_id(&n.expression),
        _ => None,
    }
}
