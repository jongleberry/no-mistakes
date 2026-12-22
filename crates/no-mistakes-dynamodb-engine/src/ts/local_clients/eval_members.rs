impl EvalCtx<'_> {
    fn eval_member(
        &self,
        object: &Expression<'_>,
        key: Option<&str>,
        key_repr: Option<&str>,
        optional: bool,
    ) -> ClientSlot {
        if let Some(name) = key {
            if let Some(slot) = self.eval_class_field_access(object, name, optional) {
                return slot;
            }
        }
        match unwrap_keep_non_null(object) {
            Expression::Identifier(id) => {
                if let (Some(collector), Some(&obj_bid), Some(kr)) =
                    (self.collector, self.index.bindings.get(&id.span.start), key_repr)
                {
                    let syn = format!("\0obj:{obj_bid}:{kr}");
                    let narrowed = collector.lookup_client_slot(&syn);
                    if narrowed.state != ClientValue::Unrelated {
                        return narrowed.downgrade_optional(optional);
                    }
                }
                match self.index.resolve_ref(id) {
                    Some(ResolvedBinding::Object(resolved)) => {
                        eval_object_slot(resolved, key, optional)
                    }
                    Some(ResolvedBinding::UnprovenObject) => ClientSlot::unproven(),
                    _ => ClientSlot::unrelated(),
                }
            }
            Expression::ObjectExpression(lit) => self.eval_inline_object(lit, key, optional),
            _ => ClientSlot::unrelated(),
        }
    }

    fn eval_inline_object(
        &self,
        lit: &ObjectExpression<'_>,
        key: Option<&str>,
        opt: bool,
    ) -> ClientSlot {
        let Some(k) = key else {
            return if lit.properties.iter().any(|p| self.inline_prop_client(p)) {
                ClientSlot::unproven()
            } else {
                ClientSlot::unrelated()
            };
        };
        let mut matched = ClientSlot::unrelated();
        for prop in &lit.properties {
            matched = self.step_inline_prop(matched, prop, k);
        }
        matched.downgrade_optional(opt)
    }

    fn step_inline_prop(
        &self,
        matched: ClientSlot,
        prop: &ObjectPropertyKind<'_>,
        k: &str,
    ) -> ClientSlot {
        match prop {
            ObjectPropertyKind::ObjectProperty(p) => match prop_key_name(&p.key).as_deref() {
                Some(n) if n == k => self.eval(&p.value),
                None => matched.join(&self.eval(&p.value)),
                Some(_) => matched,
            },
            ObjectPropertyKind::SpreadProperty(sp) => {
                if self.spread_expr_may_hold_client(&sp.argument) {
                    ClientSlot::unproven()
                } else {
                    matched.join(&ClientSlot::unrelated())
                }
            }
            ObjectPropertyKind::MethodProperty(m) if m.kind == ObjectMethodKind::Get => {
                let hit = self.getter_returns_client(m);
                match prop_key_name(&m.key).as_deref() {
                    Some(n) if n == k => {
                        if hit { ClientSlot::unproven() } else { ClientSlot::unrelated() }
                    }
                    None if hit => ClientSlot::unproven(),
                    None => matched.join(&ClientSlot::unrelated()),
                    Some(_) => matched,
                }
            }
            ObjectPropertyKind::MethodProperty(m) => match prop_key_name(&m.key).as_deref() {
                Some(n) if n == k => ClientSlot::unrelated(),
                None => matched.join(&ClientSlot::unrelated()),
                Some(_) => matched,
            },
        }
    }

    fn inline_prop_client(&self, prop: &ObjectPropertyKind<'_>) -> bool {
        match prop {
            ObjectPropertyKind::ObjectProperty(p) => self.eval(&p.value).state != ClientValue::Unrelated,
            ObjectPropertyKind::SpreadProperty(sp) => self.spread_expr_may_hold_client(&sp.argument),
            ObjectPropertyKind::MethodProperty(m) if m.kind == ObjectMethodKind::Get => {
                self.getter_returns_client(m)
            }
            ObjectPropertyKind::MethodProperty(_) => false,
        }
    }

    fn getter_returns_client(&self, m: &ObjectMethodProperty<'_>) -> bool {
        let Some(body) = m.value.body.as_deref() else { return false };
        let mut checker = GetterReturnChecker { ctx: self, found: false };
        checker.visit_function_body(body);
        checker.found
    }

    fn spread_expr_may_hold_client(&self, expr: &Expression<'_>) -> bool {
        match unwrap_keep_non_null(expr) {
            Expression::TSNonNullExpression(n) => self.spread_expr_may_hold_client(&n.expression),
            Expression::Identifier(id) => match self.index.resolve_ref(id) {
                Some(ResolvedBinding::Object(_) | ResolvedBinding::UnprovenObject) => true,
                Some(ResolvedBinding::Client(slot)) => slot.state != ClientValue::Unrelated,
                _ => self.collector.is_some_and(|c| {
                    c.lookup_client_slot(id.name.as_str()).state != ClientValue::Unrelated
                }),
            },
            Expression::ObjectExpression(lit) => lit.properties.iter().any(|p| self.inline_prop_client(p)),
            Expression::ConditionalExpression(c) => {
                self.spread_expr_may_hold_client(&c.consequent)
                    || self.spread_expr_may_hold_client(&c.alternate)
            }
            Expression::LogicalExpression(l) => match l.operator {
                LogicalOperator::Coalesce | LogicalOperator::Or => {
                    self.spread_expr_may_hold_client(&l.left)
                        || self.spread_expr_may_hold_client(&l.right)
                }
                LogicalOperator::And => self.spread_expr_may_hold_client(&l.right),
            },
            _ => false,
        }
    }
}

struct GetterReturnChecker<'c, 'a> { ctx: &'c EvalCtx<'a>, found: bool }
impl<'a> Visit<'a> for GetterReturnChecker<'_, '_> {
    fn visit_ts_type(&mut self, _: &TSType<'a>) {}
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
    fn visit_class(&mut self, _: &Class<'a>) {}
    fn visit_object_method_property(&mut self, _: &ObjectMethodProperty<'a>) {}
    fn visit_return_statement(&mut self, ret: &ReturnStatement<'a>) {
        if !self.found {
            if let Some(arg) = &ret.argument {
                self.found = self.ctx.eval(arg).state != ClientValue::Unrelated;
            }
        }
    }
}

impl TsCollector<'_> {
    pub(in crate::ts) fn eval_client_expr(&self, expr: &Expression<'_>) -> ClientSlot {
        EvalCtx { imports: &self.imports, index: &self.local_clients, collector: Some(self) }.eval(expr)
    }
    pub(super) fn eval_object_member(&self, object: &Expression<'_>, key: Option<&str>, opt: bool) -> ClientSlot {
        let kr = key.map(|k| format!("lit:{k}"));
        EvalCtx { imports: &self.imports, index: &self.local_clients, collector: Some(self) }
            .eval_member(object, key, kr.as_deref(), opt)
    }
}
pub(super) fn eval_with_index(index: &LocalClientIndex, imports: &TsDynamoImports, init: &Expression<'_>, span_start: u32) -> ClientSlot {
    EvalCtx { imports, index, collector: None }.eval(init).with_binding(index.binding_id(span_start))
}
