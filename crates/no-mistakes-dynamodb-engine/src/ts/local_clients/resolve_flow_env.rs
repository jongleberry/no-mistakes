impl Resolver {
    fn normalize_flow_key(&self, key: &FlowKey) -> FlowKey {
        match key {
            FlowKey::ClassRefField { class_bid, name } => self
                .data
                .class_by_binding
                .get(class_bid)
                .map_or_else(|| key.clone(), |&class_span| FlowKey::ClassField {
                    class_span,
                    is_static: true,
                    name: name.clone(),
                }),
            FlowKey::ObjKey(bid, kr) => {
                if let (Some(&class_span), Some(name)) =
                    (self.data.class_by_binding.get(bid), kr.strip_prefix("lit:"))
                {
                    FlowKey::ClassField {
                        class_span,
                        is_static: true,
                        name: name.to_owned(),
                    }
                } else {
                    key.clone()
                }
            }
            _ => key.clone(),
        }
    }

    fn is_stable_key_repr(&self, kr: &str) -> bool {
        if self.data.has_eval_or_with {
            return false;
        }
        match kr.strip_prefix("var:") {
            Some(s) => s
                .parse::<u32>()
                .ok()
                .is_some_and(|b| !self.data.reassigned.contains(&b)),
            None => true,
        }
    }

    fn lookup_flow_key(&mut self, key: &FlowKey, env: &FxHashMap<FlowKey, ClientSlot>) -> ClientSlot {
        if let Some(slot) = env.get(key) {
            return slot.clone();
        }
        match key {
            FlowKey::Var(bid) => match self.resolve(*bid) {
                Some(ResolvedBinding::Client(slot)) => slot,
                _ => ClientSlot::unrelated(),
            },
            FlowKey::MapKey(map, _) => match self.resolve(*map) {
                Some(ResolvedBinding::Map { wrapper, promised }) => {
                    ClientSlot::maybe_with(wrapper, promised)
                }
                Some(ResolvedBinding::UnprovenMap) => ClientSlot::unproven(),
                _ => ClientSlot::unrelated(),
            },
            FlowKey::ObjKey(obj, kr) => {
                let lit_key = kr.strip_prefix("lit:");
                match self.resolve(*obj) {
                    Some(ResolvedBinding::Object(resolved)) => eval_object_slot(&resolved, lit_key, false),
                    Some(ResolvedBinding::UnprovenObject) => ClientSlot::unproven(),
                    _ => ClientSlot::unrelated(),
                }
            }
            FlowKey::ClassField { class_span, is_static, name } => {
                self.resolve_class_field(*class_span, *is_static, name)
            }
            FlowKey::ClassRefField { .. } => ClientSlot::unrelated(),
        }
    }

    fn narrow_flow_keys(&mut self, keys: &[FlowKey], env: &mut FxHashMap<FlowKey, ClientSlot>) {
        for raw in keys {
            let key = self.normalize_flow_key(raw);
            let narrowable = match &key {
                FlowKey::Var(bid) => {
                    !self.data.has_eval_or_with
                        && (!self.data.captured_mutated.contains(bid)
                            || self.monotonic_client_vars.contains(bid))
                }
                FlowKey::MapKey(_, kr) | FlowKey::ObjKey(_, kr) => self.is_stable_key_repr(kr),
                FlowKey::ClassField { class_span, is_static, name } => {
                    let _ = self.resolve_class_field(*class_span, *is_static, name);
                    self.monotonic_class_fields
                        .contains(&(*class_span, *is_static, name.clone()))
                }
                FlowKey::ClassRefField { .. } => false,
            };
            if !narrowable {
                continue;
            }
            let mut slot = self.lookup_flow_key(&key, env);
            slot.narrow_defined();
            if slot.state != ClientValue::Unrelated {
                env.insert(key, slot);
            }
        }
    }

    fn join_flow_envs(
        &mut self,
        curr: &mut FxHashMap<FlowKey, ClientSlot>,
        other: &FxHashMap<FlowKey, ClientSlot>,
    ) {
        let mut all_keys: Vec<FlowKey> = curr.keys().chain(other.keys()).cloned().collect();
        all_keys.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
        all_keys.dedup();
        let curr_snap = curr.clone();
        for key in all_keys {
            let a = self.lookup_flow_key(&key, &curr_snap);
            let b = self.lookup_flow_key(&key, other);
            curr.insert(key, a.join(&b));
        }
    }

    fn resolve_factory(&mut self, bid: u32) -> ResolvedBinding {
        let (is_async, is_generator, linear_ret, flow_body, return_exprs, ret_hint) = {
            let decl = &self.data.factories[&bid];
            (
                decl.is_async,
                decl.is_generator,
                decl.linear_ret.clone(),
                decl.flow_body.clone(),
                decl.return_exprs.clone(),
                decl.return_type_hint.clone(),
            )
        };
        let extra_returns = self.data.assigned_factory_returns.get(&bid).cloned().unwrap_or_default();
        if !is_generator && self.single_stable(bid) {
            if let Some(stmts) = flow_body.as_deref() {
                if let Some((wrapper, promised)) = self.eval_factory_flow(stmts, is_async) {
                    return ResolvedBinding::Factory { wrapper, promised };
                }
            } else if let Some(ret) = linear_ret {
                let slot = self.eval_ir(&ret);
                if slot.state == ClientValue::Client {
                    return ResolvedBinding::Factory {
                        wrapper: slot.wrapper,
                        promised: is_async || slot.promised,
                    };
                }
                if slot.state != ClientValue::Unrelated {
                    return ResolvedBinding::UnprovenFactory;
                }
            }
        }
        let all_returns: Vec<ClientIr> = return_exprs.into_iter().chain(extra_returns).collect();
        if self.hint_is_client(&ret_hint)
            || self.evidenced_client_factories.contains(&bid)
            || all_returns.iter().any(|expr| self.eval_ir(expr).state != ClientValue::Unrelated)
        {
            return ResolvedBinding::UnprovenFactory;
        }
        if let Some((param_indices, rest_from, unproven)) = self.resolve_passthrough(bid, &all_returns) {
            return if unproven {
                ResolvedBinding::UnprovenFactory
            } else {
                ResolvedBinding::PassThroughFactory { param_indices, rest_from }
            };
        }
        ResolvedBinding::Unrelated
    }
}
