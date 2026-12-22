impl EvalCtx<'_> {
    fn eval_member_call(
        &self,
        call: &CallExpression<'_>,
        m: &oxc_ast::ast::StaticMemberExpression<'_>,
        optional: bool,
    ) -> Option<ClientSlot> {
        if m.property.name == "from"
            && is_sdk_client_class(&m.object, self.imports, &self.index.bindings)
        {
            return Some(ClientSlot::sdk_client().downgrade_optional(optional || m.optional));
        }
        if m.property.name == "resolve"
            && matches!(unwrap_keep_non_null(&m.object), Expression::Identifier(o)
                if o.name == "Promise" && is_global_id(o, &self.index.bindings))
        {
            if let Some(arg) = call.arguments.first().and_then(|a| a.as_expression()) {
                return Some(self.eval(arg).promise_of());
            }
        }
        if m.property.name == "get" {
            if let Expression::Identifier(pool) = unwrap_keep_non_null(&m.object) {
                if let (Some(collector), Some(&map_bid), Some(arg)) = (
                    self.collector,
                    self.index.bindings.get(&pool.span.start),
                    call.arguments.first().and_then(|a| a.as_expression()),
                ) {
                    if let Some(kr) = expr_key_repr(arg, &self.index.bindings) {
                        let narrowed = collector.lookup_client_slot(&format!("\0map:{map_bid}:{kr}"));
                        if narrowed.state != ClientValue::Unrelated {
                            return Some(narrowed.downgrade_optional(optional || m.optional));
                        }
                    }
                }
                return Some(match self.index.resolve_ref(pool) {
                    Some(ResolvedBinding::Map { wrapper, promised }) => {
                        ClientSlot::maybe_with(wrapper.clone(), *promised)
                    }
                    Some(ResolvedBinding::UnprovenMap) => ClientSlot::unproven(),
                    _ => ClientSlot::unrelated(),
                });
            }
        }
        self.eval_class_method_call(&m.object, m.property.name.as_str(), optional || m.optional)
    }

    fn eval_assign(&self, assign: &AssignmentExpression<'_>) -> ClientSlot {
        let rhs = self.eval(&assign.right);
        match assign.operator {
            AssignmentOperator::Assign => rhs,
            AssignmentOperator::LogicalNullish | AssignmentOperator::LogicalOr => {
                self.eval_assign_target(&assign.left).coalesce(rhs)
            }
            AssignmentOperator::LogicalAnd => {
                if self.eval_assign_target(&assign.left).state != ClientValue::Unrelated
                    || rhs.state != ClientValue::Unrelated
                {
                    ClientSlot::unproven()
                } else {
                    ClientSlot::unrelated()
                }
            }
            _ => ClientSlot::unrelated(),
        }
    }

    fn eval_assign_target(&self, target: &AssignmentTarget<'_>) -> ClientSlot {
        match target {
            AssignmentTarget::AssignmentTargetIdentifier(id) => self.lookup_id(id),
            AssignmentTarget::StaticMemberExpression(m) => {
                let name = m.property.name.as_str();
                self.eval_member(&m.object, Some(name), Some(&format!("lit:{name}")), m.optional)
            }
            AssignmentTarget::ComputedMemberExpression(m) => {
                let key = static_member_key(&m.expression);
                let kr = expr_key_repr(&m.expression, &self.index.bindings);
                self.eval_member(&m.object, key.as_deref(), kr.as_deref(), m.optional)
            }
            AssignmentTarget::PrivateFieldExpression(p) => self.eval_private_field(p, p.optional),
            _ => ClientSlot::unrelated(),
        }
    }

    fn eval_private_field(&self, p: &PrivateFieldExpression<'_>, optional: bool) -> ClientSlot {
        let name = format!("#{}", p.field.name.as_str());
        self.eval_class_field_access(&p.object, &name, optional)
            .unwrap_or_else(ClientSlot::unrelated)
    }

    fn eval_class_field_access(
        &self,
        object: &Expression<'_>,
        name: &str,
        optional: bool,
    ) -> Option<ClientSlot> {
        let (class_span, is_static) = match unwrap_keep_non_null(object) {
            Expression::ThisExpression(_) => self.class_ctx()?,
            Expression::Identifier(id) => match self.index.resolve_ref(id) {
                Some(ResolvedBinding::Class(span)) => (*span, true),
                _ => return None,
            },
            _ => return None,
        };
        if let Some(collector) = self.collector {
            let syn = format!("\0field:{class_span}:{is_static}:{name}");
            let narrowed = collector.lookup_client_slot(&syn);
            if narrowed.state != ClientValue::Unrelated {
                return Some(narrowed.downgrade_optional(optional));
            }
        }
        self.index
            .class_field_slot(class_span, is_static, name)
            .map(|s| s.downgrade_optional(optional))
    }

    fn eval_class_method_call(
        &self,
        object: &Expression<'_>,
        name: &str,
        optional: bool,
    ) -> Option<ClientSlot> {
        let (class_span, is_static) = match unwrap_keep_non_null(object) {
            Expression::ThisExpression(_) => self.class_ctx()?,
            Expression::Identifier(id) => match self.index.resolve_ref(id) {
                Some(ResolvedBinding::Class(span)) => (*span, true),
                Some(ResolvedBinding::ClassInstance(span)) => (*span, false),
                _ => return None,
            },
            _ => return None,
        };
        match self.index.class_method_binding(class_span, is_static, name)? {
            ResolvedBinding::Factory { wrapper, promised } => {
                Some(ClientSlot::client_with(wrapper.clone(), *promised).downgrade_optional(optional))
            }
            ResolvedBinding::UnprovenFactory => Some(ClientSlot::unproven()),
            _ => None,
        }
    }
}
