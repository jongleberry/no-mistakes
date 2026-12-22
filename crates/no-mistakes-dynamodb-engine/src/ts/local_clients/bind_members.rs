impl LocalClientIndex {
    pub(in crate::ts) fn synthetic_narrowed_slot(&self, key: &str) -> Option<(String, ClientSlot)> {
        if let Some(rest) = key.strip_prefix("\0map:") {
            let (bid_s, kr) = rest.split_once(':')?;
            let map_bid = bid_s.parse::<u32>().ok()?;
            if !self.is_stable_key_repr(kr) {
                return None;
            }
            if let Some(ResolvedBinding::Map { wrapper, promised }) = self.resolve_by_bid(map_bid) {
                return Some((
                    key.to_owned(),
                    ClientSlot::client_with(wrapper.clone(), *promised),
                ));
            }
            return None;
        }
        if let Some(rest) = key.strip_prefix("\0obj:") {
            let (bid_s, kr) = rest.split_once(':')?;
            let obj_bid = bid_s.parse::<u32>().ok()?;
            if !self.is_stable_key_repr(kr) {
                return None;
            }
            if let Some(ResolvedBinding::Class(span)) = self.resolve_by_bid(obj_bid) {
                let name = kr.strip_prefix("lit:")?;
                let mut slot = self.class_field_slot(*span, true, name)?;
                slot.narrow_defined();
                return Some((format!("\0field:{span}:true:{name}"), slot));
            }
            if let Some(ResolvedBinding::Object(obj)) = self.resolve_by_bid(obj_bid) {
                let lit_key = kr.strip_prefix("lit:");
                let mut slot = eval_object_slot(obj, lit_key, false);
                slot.narrow_defined();
                if slot.state != ClientValue::Unrelated {
                    return Some((key.to_owned(), slot));
                }
            }
            return None;
        }
        if let Some(rest) = key.strip_prefix("\0field:") {
            let mut parts = rest.splitn(3, ':');
            let span = parts.next()?.parse::<u32>().ok()?;
            let is_static = parts.next()? == "true";
            let name = parts.next()?;
            let mut slot = self.class_field_slot(span, is_static, name)?;
            slot.narrow_defined();
            if slot.state != ClientValue::Unrelated {
                return Some((key.to_owned(), slot));
            }
            return None;
        }
        if let Some(rest) = key.strip_prefix("\0cfield:") {
            let (bid_s, name) = rest.split_once(':')?;
            let class_bid = bid_s.parse::<u32>().ok()?;
            let Some(ResolvedBinding::Class(span)) = self.resolve_by_bid(class_bid) else {
                return None;
            };
            let mut slot = self.class_field_slot(*span, true, name)?;
            slot.narrow_defined();
            if slot.state != ClientValue::Unrelated {
                return Some((format!("\0field:{span}:true:{name}"), slot));
            }
        }
        None
    }
}

impl TsCollector<'_> {
    pub(in crate::ts) fn assign_member_client_from_expr(
        &mut self,
        target: &AssignmentTarget<'_>,
        rhs: &Expression<'_>,
        op: AssignmentOperator,
    ) {
        let rhs_slot = self.eval_client_expr(rhs);
        let key_and_base = match target {
            AssignmentTarget::StaticMemberExpression(m) => {
                let name = m.property.name.as_str();
                self.member_target_key_and_base(&m.object, Some(name), Some(&format!("lit:{name}")))
            }
            AssignmentTarget::ComputedMemberExpression(m) => {
                let key = super::static_member_key(&m.expression);
                let kr = expr_key_repr(&m.expression, &self.local_clients.bindings);
                self.member_target_key_and_base(&m.object, key.as_deref(), kr.as_deref())
            }
            AssignmentTarget::PrivateFieldExpression(p) => {
                let name = format!("#{}", p.field.name.as_str());
                self.class_field_target_key_and_base(&p.object, &name)
            }
            _ => None,
        };
        let Some((syn_key, base)) = key_and_base else {
            return;
        };
        let next = match op {
            AssignmentOperator::Assign => rhs_slot,
            AssignmentOperator::LogicalNullish | AssignmentOperator::LogicalOr => {
                base.coalesce(rhs_slot)
            }
            AssignmentOperator::LogicalAnd => ClientSlot::unproven(),
            _ => ClientSlot::unrelated(),
        };
        self.bind_synthetic_client_var(syn_key, next);
    }

    fn class_field_target_key_and_base(
        &self,
        object: &Expression<'_>,
        name: &str,
    ) -> Option<(String, ClientSlot)> {
        let (class_span, is_static) = match unwrap_keep_non_null(object) {
            Expression::ThisExpression(_) => self.current_class?,
            Expression::Identifier(id) => match self.local_clients.resolve_ref(id) {
                Some(ResolvedBinding::Class(span)) => (*span, true),
                _ => return None,
            },
            _ => return None,
        };
        let base = self.local_clients.class_field_slot(class_span, is_static, name)?;
        let syn = format!("\0field:{class_span}:{is_static}:{name}");
        let cur = self.lookup_client_slot(&syn);
        let prev = if cur.state != ClientValue::Unrelated { cur } else { base };
        Some((syn, prev))
    }

    fn member_target_key_and_base(
        &self,
        object: &Expression<'_>,
        key: Option<&str>,
        key_repr: Option<&str>,
    ) -> Option<(String, ClientSlot)> {
        if let Some(name) = key {
            if let Some(found) = self.class_field_target_key_and_base(object, name) {
                return Some(found);
            }
        }
        let Expression::Identifier(id) = unwrap_keep_non_null(object) else {
            return None;
        };
        let obj_bid = *self.local_clients.bindings.get(&id.span.start)?;
        let kr = key_repr?;
        if !self.local_clients.is_stable_key_repr(kr) {
            return None;
        }
        let Some(ResolvedBinding::Object(obj)) = self.local_clients.resolve_by_bid(obj_bid) else {
            return None;
        };
        let base = eval_object_slot(obj, key, false);
        let syn = format!("\0obj:{obj_bid}:{kr}");
        let cur = self.lookup_client_slot(&syn);
        let prev = if cur.state != ClientValue::Unrelated { cur } else { base };
        Some((syn, prev))
    }

    pub(in crate::ts) fn record_map_call_effect(&mut self, call: &CallExpression<'_>) {
        let Expression::StaticMemberExpression(m) = unwrap_keep_non_null(&call.callee) else {
            return;
        };
        let Expression::Identifier(pool) = unwrap_keep_non_null(&m.object) else {
            return;
        };
        let Some(&map_bid) = self.local_clients.bindings.get(&pool.span.start) else {
            return;
        };
        match m.property.name.as_str() {
            "set" if call.arguments.len() == 2 => {
                let Some(ResolvedBinding::Map { wrapper, promised }) =
                    self.local_clients.resolve_by_bid(map_bid).cloned()
                else {
                    return;
                };
                let Some(key_expr) = call.arguments.first().and_then(|a| a.as_expression()) else {
                    return;
                };
                let Some(val_expr) = call.arguments.get(1).and_then(|a| a.as_expression()) else {
                    return;
                };
                let Some(kr) = expr_key_repr(key_expr, &self.local_clients.bindings) else {
                    return;
                };
                if !self.local_clients.is_stable_key_repr(&kr) {
                    return;
                }
                let val_slot = self.eval_client_expr(val_expr);
                if val_slot.state == ClientValue::Client && val_slot.promised == promised {
                    self.bind_synthetic_client_var(
                        format!("\0map:{map_bid}:{kr}"),
                        ClientSlot::client_with(wrapper, promised),
                    );
                }
            }
            "delete" | "clear" => {
                let prefix = format!("\0map:{map_bid}:");
                for scope in &mut self.client_var_scopes {
                    scope.retain(|k, _| !k.starts_with(&prefix));
                }
            }
            _ => {}
        }
    }
}
