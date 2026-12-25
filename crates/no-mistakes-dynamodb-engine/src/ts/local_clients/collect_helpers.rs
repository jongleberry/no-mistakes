impl Collector<'_> {
    fn bid(&self, start: u32) -> u32 {
        self.bindings.get(&start).copied().unwrap_or(start)
    }

    fn current_fn(&self) -> u32 {
        self.fn_stack.last().copied().unwrap_or(0)
    }

    fn record_decl(&mut self, start: u32) -> u32 {
        let bid = self.bid(start);
        *self.decl_counts.entry(bid).or_default() += 1;
        let cur = self.current_fn();
        self.decl_fn.entry(bid).or_insert(cur);
        bid
    }

    fn mark_write(&mut self, start: u32) {
        let bid = self.bid(start);
        self.reassigned.insert(bid);
        if !self.safe_assign_target_spans.contains(&start) {
            self.has_unsafe_write.insert(bid);
            self.invalidate_local_assign(bid);
        }
        if self.decl_fn.get(&bid).copied() != Some(self.current_fn()) {
            self.captured_mutated.insert(bid);
        }
    }

    fn mark_map_safe_id(&mut self, expr: &Expression<'_>) {
        if let Expression::Identifier(id) = unwrap_keep_non_null(expr) {
            self.map_safe_ref_spans.insert(id.span.start);
        }
    }

    fn mark_obj_safe_id(&mut self, expr: &Expression<'_>) {
        if let Expression::Identifier(id) = unwrap_keep_non_null(expr) {
            self.obj_safe_ref_spans.insert(id.span.start);
        }
    }

    fn mark_safe_set_chain(&mut self, expr: &Expression<'_>) {
        let Expression::CallExpression(call) = unwrap_keep_non_null(expr) else { return };
        if call.optional { return; }
        let Expression::StaticMemberExpression(m) = unwrap_keep_non_null(&call.callee) else { return };
        if m.optional || m.property.name != "set" { return; }
        if let Expression::Identifier(id) = unwrap_keep_non_null(&m.object) {
            self.map_safe_ref_spans.insert(id.span.start);
        } else {
            self.mark_safe_set_chain(&m.object);
        }
    }

    fn record_obj_method_call(&mut self, id: &IdentifierReference<'_>, method: Option<String>) {
        if let Some(&bid) = self.bindings.get(&id.span.start) {
            self.obj_method_calls.entry(bid).or_default().push(method);
        }
    }

    fn record_map_set(&mut self, call: &CallExpression<'_>) {
        let Expression::StaticMemberExpression(m) = unwrap_keep_non_null(&call.callee) else { return };
        if m.property.name != "set" { return }
        let Some(root_bid) = self.root_set_receiver(&m.object) else { return };
        let has_spread = call.arguments.iter().any(|a| matches!(a, Argument::SpreadElement(_)));
        let valid_shape = !call.optional && !m.optional && call.arguments.len() == 2 && !has_spread;
        let arg1 = call.arguments.get(1).and_then(Argument::as_expression);
        let value = arg1.map(|e| lower_expr(e, self.imports, self.bindings, &self.types));
        let reaching = arg1.and_then(|e| self.reaching_ir_for_expr(e));
        self.maps.entry(root_bid).or_insert_with(|| MapDecl {
            is_const: false, init_ok: true, init_values: Vec::new(), init_sources: Vec::new(),
            type_hint: TypeHint::default(), sets: Vec::new(),
        }).sets.push(MapSet { value, reaching, valid_shape });
    }

    fn root_set_receiver(&self, expr: &Expression<'_>) -> Option<u32> {
        let mut cur = unwrap_keep_non_null(expr);
        for _ in 0..16 {
            match cur {
                Expression::Identifier(id) => return self.bindings.get(&id.span.start).copied(),
                Expression::CallExpression(c) => {
                    let Expression::StaticMemberExpression(m) = unwrap_keep_non_null(&c.callee)
                    else { return None };
                    if m.property.name != "set" { return None; }
                    cur = unwrap_keep_non_null(&m.object);
                }
                _ => return None,
            }
        }
        None
    }

    fn record_obj_write(&mut self, id: &IdentifierReference<'_>, write: ObjectWrite) {
        self.obj_safe_ref_spans.insert(id.span.start);
        if let Some(&bid) = self.bindings.get(&id.span.start) {
            self.objects.entry(bid).or_insert_with(|| ObjectDecl {
                is_const: false, init_props: Vec::new(), writes: Vec::new(), has_bad_write: false,
            }).writes.push(write);
        }
    }

    fn record_init_candidate(
        &mut self,
        bid: u32,
        is_const: bool,
        init: &Expression<'_>,
        ann: Option<&TSType<'_>>,
    ) {
        if is_sdk_command_new(init, self.imports, self.bindings) {
            self.cmd_bindings.insert(bid);
        }
        let mut map_hint = ann.map_or_else(TypeHint::default, |ty| self.types.is_map_hint(ty));
        map_hint.merge(self.types.expr_cast_map_hint(init));
        match unwrap_keep_non_null(init) {
            Expression::ArrowFunctionExpression(f) => {
                let (linear_ret, return_exprs) =
                    self.lower_factory_body(f.body.as_expression(), f.body.as_function_body());
                let flow_body = f.body.as_function_body().map(|b| {
                    super::flow_ir::lower_flow_body(b, self.imports, self.bindings, &self.types, self.current_class_ctx())
                });
                let (params, rest_param, return_type_hint) =
                    self.extract_factory_sig(Some(bid), &f.params, f.return_type.as_deref());
                self.record_fn_return_entries(bid, f.body.as_expression(), f.body.as_function_body());
                self.factories.insert(bid, FactoryDecl { is_async: f.r#async, is_generator: false, linear_ret, flow_body, return_exprs, params, rest_param, return_type_hint });
            }
            Expression::FunctionExpression(f) => {
                let (linear_ret, return_exprs) = self.lower_factory_body(None, f.body.as_deref());
                let flow_body = f.body.as_deref().map(|b| {
                    super::flow_ir::lower_flow_body(b, self.imports, self.bindings, &self.types, self.current_class_ctx())
                });
                let (params, rest_param, return_type_hint) =
                    self.extract_factory_sig(Some(bid), &f.params, f.return_type.as_deref());
                self.record_fn_return_entries(bid, None, f.body.as_deref());
                self.factories.insert(bid, FactoryDecl { is_async: f.r#async, is_generator: f.generator, linear_ret, flow_body, return_exprs, params, rest_param, return_type_hint });
            }
            Expression::NewExpression(new) if matches!(unwrap_keep_non_null(&new.callee), Expression::Identifier(id) if id.name == "Map" && is_global_id(id, self.bindings)) => {
                let (init_ok, init_values, init_sources, arg_hint) = self.lower_map_init(new);
                map_hint.merge(arg_hint);
                let entry = self.maps.entry(bid).or_insert_with(|| MapDecl { is_const, init_ok, init_values: Vec::new(), init_sources: Vec::new(), type_hint: TypeHint::default(), sets: Vec::new() });
                entry.is_const = is_const;
                entry.init_ok = init_ok;
                entry.init_values = init_values;
                entry.init_sources = init_sources;
                entry.type_hint.merge(map_hint);
            }
            Expression::NewExpression(new) if !super::is_direct_client_init(init, self.imports, self.bindings) => {
                if let Expression::Identifier(id) = unwrap_keep_non_null(&new.callee) {
                    if let Some(&class_bid) = self.bindings.get(&id.span.start) {
                        self.class_instances.insert(bid, (is_const, class_bid));
                    }
                }
                self.insert_const_init(bid, is_const, init);
            }
            Expression::ObjectExpression(obj) => self.set_object_decl(bid, is_const, Some(obj)),
            Expression::CallExpression(call) => match self.object_freeze_or_null(call) {
                Some(obj) => self.set_object_decl(bid, is_const, obj),
                None => { self.record_local_entries(bid, init); self.insert_const_init(bid, is_const, init); }
            },
            _ => { self.record_local_entries(bid, init); self.insert_const_init(bid, is_const, init); }
        }
    }

    fn insert_const_init(&mut self, bid: u32, is_const: bool, init: &Expression<'_>) {
        let alias_target = match unwrap_keep_non_null(init) {
            Expression::Identifier(id) => self.bindings.get(&id.span.start).copied(),
            _ => None,
        };
        let value = lower_expr(init, self.imports, self.bindings, &self.types);
        self.const_inits.insert(bid, ConstInit { is_const, alias_target, value });
    }

    fn set_object_decl(&mut self, bid: u32, is_const: bool, init_obj: Option<&ObjectExpression<'_>>) {
        let init_props = self.lower_object_props(init_obj);
        let entry = self.objects.entry(bid).or_insert_with(|| ObjectDecl { is_const, init_props: Vec::new(), writes: Vec::new(), has_bad_write: false });
        entry.is_const = is_const;
        entry.init_props = init_props;
    }

    fn object_freeze_or_null<'c>(&self, call: &'c CallExpression<'c>) -> Option<Option<&'c ObjectExpression<'c>>> {
        let Expression::StaticMemberExpression(m) = unwrap_keep_non_null(&call.callee) else { return None };
        let Expression::Identifier(obj) = unwrap_keep_non_null(&m.object) else { return None };
        if obj.name != "Object" || !is_global_id(obj, self.bindings) || call.arguments.len() != 1 { return None; }
        let arg = unwrap_keep_non_null(call.arguments.first()?.as_expression()?);
        match (m.property.name.as_str(), arg) {
            ("freeze", Expression::ObjectExpression(o)) => Some(Some(o)),
            ("create", Expression::NullLiteral(_)) => Some(None),
            _ => None,
        }
    }
}

fn local_pattern_id(pat: &BindingPattern<'_>) -> Option<u32> {
    match pat {
        BindingPattern::BindingIdentifier(id) => Some(id.span.start),
        BindingPattern::AssignmentPattern(ap) => local_pattern_id(&ap.left),
        _ => None,
    }
}