impl Collector<'_> {
    fn extract_factory_sig(
        &mut self,
        bid: Option<u32>,
        params: &FormalParameters<'_>,
        return_type: Option<&TSTypeAnnotation<'_>>,
    ) -> (Vec<FactoryParam>, Option<(usize, u32, TypeHint)>, TypeHint) {
        let mut out = Vec::new();
        for param in &params.items {
            let ann = param.type_annotation.as_ref().map(|a| &a.type_annotation);
            let (pat, default_val) = match &param.pattern {
                BindingPattern::AssignmentPattern(ap) => (
                    &ap.left,
                    Some(lower_expr(&ap.right, self.imports, self.bindings, &self.types)),
                ),
                other => (
                    other,
                    param
                        .initializer
                        .as_deref()
                        .map(|e| lower_expr(e, self.imports, self.bindings, &self.types)),
                ),
            };
            let (binding, type_hint) = self.lower_param_pattern(pat, ann);
            out.push(FactoryParam {
                binding,
                type_hint,
                default_val,
            });
        }
        let rest_param = params.rest.as_ref().and_then(|rest| {
            let BindingPattern::BindingIdentifier(id) = &rest.rest.argument else {
                return None;
            };
            let b = self.bid(id.span.start);
            let hint = rest
                .type_annotation
                .as_ref()
                .map_or_else(TypeHint::default, |a| {
                    self.types.is_client_array_hint(&a.type_annotation)
                });
            Self::merge_hint(&mut self.typed_client_arrays, b, hint.clone());
            Some((params.items.len(), b, hint))
        });
        let ret_hint = return_type.map_or_else(TypeHint::default, |rt| {
            if let Some(b) = bid {
                Self::merge_hint(
                    &mut self.typed_client_entries,
                    b,
                    self.types.is_entries_hint(&rt.type_annotation),
                );
                Self::merge_hint(
                    &mut self.typed_client_maps,
                    b,
                    self.types.is_map_hint(&rt.type_annotation),
                );
                Self::merge_hint(
                    &mut self.typed_client_records,
                    b,
                    self.types.is_record_hint(&rt.type_annotation),
                );
            }
            self.types.is_client_hint(&rt.type_annotation)
        });
        (out, rest_param, ret_hint)
    }

    fn lower_param_pattern(
        &mut self,
        pat: &BindingPattern<'_>,
        ann: Option<&TSType<'_>>,
    ) -> (u32, TypeHint) {
        match pat {
            BindingPattern::BindingIdentifier(id) => {
                let b = self.bid(id.span.start);
                let mut h = TypeHint::default();
                if let Some(ty) = ann {
                    h = self.types.is_client_hint(ty);
                    self.record_type_hints_for_ty(b, ty);
                }
                (b, h)
            }
            BindingPattern::ObjectPattern(obj) => {
                if let Some(ty) = ann {
                    for prop in &obj.properties {
                        let Some(key) = prop_key_name(&prop.key) else {
                            continue;
                        };
                        let h = self.types.prop_client_hint(ty, &key);
                        if let (false, Some(id)) = (h.is_empty(), local_pattern_id(&prop.value)) {
                            let b = self.bid(id);
                            Self::merge_hint(&mut self.typed_client_vars, b, h);
                        }
                    }
                }
                (u32::MAX, TypeHint::default())
            }
            _ => (u32::MAX, TypeHint::default()),
        }
    }

    fn record_client_use_expr(&mut self, expr: &Expression<'_>) {
        match extract_use_target(expr, self.bindings) {
            ClientUseTarget::Map(m) => {
                self.evidenced_client_maps.insert(m);
            }
            ClientUseTarget::Binding(b) => {
                self.evidenced_client_bindings.insert(b);
            }
            ClientUseTarget::Call { callee, args } => {
                self.use_targets
                    .push((None, ClientUseTarget::Call { callee, args }));
            }
            ClientUseTarget::None => {}
        }
    }

    fn record_hinted_client_use_expr(&mut self, hint: TypeHint, expr: &Expression<'_>) {
        let target = extract_use_target(expr, self.bindings);
        if !matches!(target, ClientUseTarget::None) {
            self.use_targets.push((Some(hint), target));
        }
    }

    fn is_known_cmd_expr(&self, expr: &Expression<'_>) -> bool {
        if is_sdk_command_new(expr, self.imports, self.bindings) {
            return true;
        }
        if let Expression::Identifier(id) = unwrap_expr_keep_non_null_deep(expr) {
            return self
                .bindings
                .get(&id.span.start)
                .is_some_and(|b| self.cmd_bindings.contains(b));
        }
        false
    }

    fn record_call_evidence(&mut self, call: &CallExpression<'_>) {
        let callee = unwrap_keep_non_null(&call.callee);
        if let Expression::StaticMemberExpression(m) = callee {
            let prop = m.property.name.as_str();
            if prop == "send" {
                if let Some(arg0) = call.arguments.first().and_then(Argument::as_expression) {
                    if self.is_known_cmd_expr(arg0) {
                        self.record_client_use_expr(&m.object);
                    }
                }
            } else if prop == "from"
                && super::is_sdk_client_class(&m.object, self.imports, self.bindings)
            {
                if let Some(arg0) = call.arguments.first().and_then(Argument::as_expression) {
                    self.record_client_use_expr(arg0);
                }
            } else if prop == "push" {
                self.record_array_push(m, call);
            }
        } else if let Expression::Identifier(id) = callee {
            if self
                .bindings
                .get(&id.span.start)
                .is_some_and(|b| self.imports.sdk_paginator_bindings.contains(b))
            {
                self.record_paginator_client_arg(call);
            } else if let Some(&fn_bid) = self.bindings.get(&id.span.start) {
                for (i, arg) in call.arguments.iter().enumerate() {
                    if let Some(expr) = arg.as_expression() {
                        let target = extract_use_target(expr, self.bindings);
                        if !matches!(target, ClientUseTarget::None) {
                            self.call_arg_uses.push(CallArgUse {
                                callee: fn_bid,
                                arg_index: i,
                                target,
                            });
                        }
                    }
                }
            }
        }
    }
}
