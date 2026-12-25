impl Collector<'_> {
    fn record_array_push(
        &mut self,
        m: &oxc_ast::ast::StaticMemberExpression<'_>,
        call: &CallExpression<'_>,
    ) {
        let Expression::Identifier(arr) = unwrap_keep_non_null(&m.object) else {
            return;
        };
        let Some(&bid) = self.bindings.get(&arr.span.start) else {
            return;
        };
        let mut vals = Vec::new();
        for arg in &call.arguments {
            match arg {
                Argument::SpreadElement(sp) => {
                    let srcs = lower_entries_source(
                        &sp.argument,
                        self.imports,
                        self.bindings,
                        &self.types,
                    );
                    self.local_entries.entry(bid).or_default().extend(srcs);
                }
                other => {
                    if let Some(val) = other.as_expression().and_then(pair_value_expr) {
                        vals.push(lower_expr(val, self.imports, self.bindings, &self.types));
                    }
                }
            }
        }
        if !vals.is_empty() {
            self.local_entries
                .entry(bid)
                .or_default()
                .push(EntriesIr::ArrayValues(vals));
        }
    }

    fn record_paginator_client_arg(&mut self, call: &CallExpression<'_>) {
        let Some(Expression::ObjectExpression(cfg)) =
            call.arguments.first().and_then(Argument::as_expression)
        else {
            return;
        };
        for prop in &cfg.properties {
            if let ObjectPropertyKind::ObjectProperty(p) = prop {
                if prop_key_name(&p.key).as_deref() == Some("client") {
                    self.record_client_use_expr(&p.value);
                }
            }
        }
    }

    fn record_for_of_map_iter(&mut self, stmt: &ForOfStatement<'_>) {
        let right = unwrap_expr_keep_non_null_deep(&stmt.right);
        let map_bid = match right {
            Expression::Identifier(id) => self.bindings.get(&id.span.start).copied(),
            Expression::CallExpression(call) => match unwrap_keep_non_null(&call.callee) {
                Expression::StaticMemberExpression(m)
                    if matches!(m.property.name.as_str(), "values" | "entries") =>
                {
                    match unwrap_expr_keep_non_null_deep(&m.object) {
                        Expression::Identifier(id) => self.bindings.get(&id.span.start).copied(),
                        _ => None,
                    }
                }
                _ => None,
            },
            _ => None,
        };
        let Some(map_bid) = map_bid else { return };
        let pat = match &stmt.left {
            oxc_ast::ast::ForStatementLeft::VariableDeclaration(var) => {
                var.declarations.first().map(|d| &d.id)
            }
            _ => None,
        };
        let Some(pat) = pat else { return };
        let val_bid = match pat {
            BindingPattern::BindingIdentifier(id) => Some(self.bid(id.span.start)),
            BindingPattern::ArrayPattern(arr) => arr.elements.get(1).and_then(|el| match el {
                oxc_ast::ast::ArrayPatternElement::BindingIdentifier(id) => {
                    Some(self.bid(id.span.start))
                }
                oxc_ast::ast::ArrayPatternElement::AssignmentPattern(ap) => {
                    local_pattern_id(&ap.left).map(|s| self.bid(s))
                }
                _ => None,
            }),
            _ => None,
        };
        if let Some(val_bid) = val_bid {
            self.map_iter_vars.insert(val_bid, map_bid);
        }
    }

    fn record_local_entries(&mut self, bid: u32, init: &Expression<'_>) {
        if matches!(
            unwrap_expr_keep_non_null_deep(init),
            Expression::ArrayExpression(_) | Expression::CallExpression(_)
        ) {
            let srcs = lower_entries_source(init, self.imports, self.bindings, &self.types);
            if !srcs.is_empty() {
                self.local_entries.entry(bid).or_default().extend(srcs);
            }
        }
    }

    fn record_fn_return_entries(
        &mut self,
        bid: u32,
        expr: Option<&Expression<'_>>,
        block: Option<&FunctionBody<'_>>,
    ) {
        let mut out = Vec::new();
        if let Some(e) = expr {
            out.extend(lower_entries_source(e, self.imports, self.bindings, &self.types));
        } else if let Some(b) = block {
            for stmt in &b.statements {
                if let Statement::ReturnStatement(ret) = stmt {
                    if let Some(arg) = &ret.argument {
                        out.extend(lower_entries_source(arg, self.imports, self.bindings, &self.types));
                    }
                }
            }
        }
        if !out.is_empty() {
            self.fn_return_entries.entry(bid).or_default().extend(out);
        }
    }

    fn record_fn_decl(&mut self, bid: u32, func: &Function<'_>) {
        let (linear_ret, return_exprs) = self.lower_factory_body(None, func.body.as_deref());
        let flow_body = func.body.as_deref().map(|b| {
            super::flow_ir::lower_flow_body(b, self.imports, self.bindings, &self.types, self.current_class_ctx())
        });
        let (params, rest_param, return_type_hint) =
            self.extract_factory_sig(Some(bid), &func.params, func.return_type.as_deref());
        self.record_fn_return_entries(bid, None, func.body.as_deref());
        self.factories.insert(bid, FactoryDecl { is_async: func.r#async, is_generator: func.generator, linear_ret, flow_body, return_exprs, params, rest_param, return_type_hint });
    }

    fn record_param_type_hints(&mut self, params: &FormalParameters<'_>) {
        for param in &params.items {
            if let Some(ty) = param.type_annotation.as_ref().map(|a| &a.type_annotation) {
                let pat = match &param.pattern {
                    BindingPattern::AssignmentPattern(ap) => &ap.left,
                    other => other,
                };
                self.lower_param_pattern(pat, Some(ty));
            }
        }
    }

    fn record_cast_use(&mut self, span_start: u32, ty: &TSType<'_>, expr: &Expression<'_>) {
        if super::is_absence_literal(expr, self.bindings) {
            return;
        }
        let hint = self.types.is_client_hint(ty);
        if !hint.is_empty() {
            Self::merge_hint(&mut self.cast_client_hints, span_start, hint.clone());
            self.record_hinted_client_use_expr(hint, expr);
        }
    }

    fn record_call_member(&mut self, call: &CallExpression<'_>) {
        let callee = unwrap_keep_non_null(&call.callee);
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
            } else if prop == "assign"
                && matches!(unwrap_keep_non_null(&m.object), Expression::Identifier(o)
                    if o.name == "Object" && is_global_id(o, self.bindings))
            {
                if let Some(arg) = call.arguments.first().and_then(Argument::as_expression) {
                    self.invalidate_class_ts_private(arg);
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
    }
}
