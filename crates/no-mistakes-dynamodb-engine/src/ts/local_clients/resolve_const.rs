impl Resolver {
    fn resolve_const(&mut self, bid: u32) -> ResolvedBinding {
        let (is_const, alias_target, value) = {
            let decl = &self.data.const_inits[&bid];
            (decl.is_const, decl.alias_target, decl.value.clone())
        };
        if !is_const || !self.single_stable(bid) {
            return self.resolve_unstable_const(bid, alias_target, &value);
        }
        if let Some(target) = alias_target {
            if let Some(
                res @ (ResolvedBinding::Factory { .. }
                | ResolvedBinding::PassThroughFactory { .. }
                | ResolvedBinding::UnprovenFactory
                | ResolvedBinding::UnprovenMap
                | ResolvedBinding::UnprovenObject),
            ) = self.resolve(target)
            {
                return res;
            }
        }
        if self
            .data
            .typed_client_maps
            .get(&bid)
            .cloned()
            .is_some_and(|h| self.hint_is_client(&h))
        {
            return ResolvedBinding::UnprovenMap;
        }
        let slot = self.eval_ir(&value);
        if slot.state != ClientValue::Unrelated {
            ResolvedBinding::Client(slot)
        } else if self
            .data
            .typed_client_vars
            .get(&bid)
            .cloned()
            .is_some_and(|h| self.hint_is_client(&h))
        {
            ResolvedBinding::Client(ClientSlot::unproven())
        } else {
            ResolvedBinding::Unrelated
        }
    }

    fn resolve_lazy_var(&mut self, bid: u32, value: &ClientIr) -> Option<ResolvedBinding> {
        if self.data.has_eval_or_with
            || self.data.exported.contains(&bid)
            || self.data.has_unsafe_write.contains(&bid)
            || self.data.decl_counts.get(&bid).copied().unwrap_or(0) > 1
        {
            return None;
        }
        let writes = self.data.assigned_values.get(&bid)?.clone();
        if writes.is_empty() {
            return None;
        }
        let mut starts_absent = false;
        let mut wrapper_agree: Option<Option<String>> = None;
        let mut promised_agree: Option<bool> = None;
        if matches!(value, ClientIr::Absence) {
            starts_absent = true;
        } else {
            let init_slot = self.eval_ir(value);
            match init_slot.state {
                ClientValue::Client => {
                    promised_agree = Some(init_slot.promised);
                    merge_wrapper(&mut wrapper_agree, init_slot.wrapper);
                }
                ClientValue::MaybeClient => {
                    starts_absent = true;
                    promised_agree = Some(init_slot.promised);
                    merge_wrapper(&mut wrapper_agree, init_slot.wrapper);
                }
                _ => return None,
            }
        }
        for (val, reaching) in &writes {
            let ir = self.effective_write_ir(Some(val), reaching.as_ref())?;
            let slot = self.eval_ir(ir);
            if slot.state != ClientValue::Client {
                return None;
            }
            match promised_agree {
                None => promised_agree = Some(slot.promised),
                Some(prev) if prev != slot.promised => return None,
                Some(_) => {}
            }
            merge_wrapper(&mut wrapper_agree, slot.wrapper);
        }
        let promised = promised_agree?;
        let wrapper = wrapper_agree.flatten();
        self.monotonic_client_vars.insert(bid);
        let slot = if starts_absent {
            ClientSlot::maybe_with(wrapper, promised)
        } else {
            ClientSlot::client_with(wrapper, promised)
        };
        Some(ResolvedBinding::Client(slot))
    }

    fn resolve_unstable_const(
        &mut self,
        bid: u32,
        alias_target: Option<u32>,
        value: &ClientIr,
    ) -> ResolvedBinding {
        if let Some(target) = alias_target {
            match self.resolve(target) {
                Some(
                    ResolvedBinding::Factory { .. }
                    | ResolvedBinding::PassThroughFactory { .. }
                    | ResolvedBinding::UnprovenFactory,
                ) => return ResolvedBinding::UnprovenFactory,
                Some(ResolvedBinding::Map { .. } | ResolvedBinding::UnprovenMap) => {
                    return ResolvedBinding::UnprovenMap;
                }
                Some(ResolvedBinding::Object(_) | ResolvedBinding::UnprovenObject) => {
                    return ResolvedBinding::UnprovenObject;
                }
                _ => {}
            }
        }
        if self
            .data
            .typed_client_maps
            .get(&bid)
            .cloned()
            .is_some_and(|h| self.hint_is_client(&h))
        {
            return ResolvedBinding::UnprovenMap;
        }
        let assigned_fn = self
            .data
            .assigned_factory_returns
            .get(&bid)
            .cloned()
            .unwrap_or_default();
        if assigned_fn
            .iter()
            .any(|expr| self.eval_ir(expr).state != ClientValue::Unrelated)
        {
            return ResolvedBinding::UnprovenFactory;
        }
        if let Some(resolved) = self.resolve_lazy_var(bid, value) {
            return resolved;
        }
        let assigned_vals = self
            .data
            .assigned_values
            .get(&bid)
            .cloned()
            .unwrap_or_default();
        if self.eval_ir(value).state != ClientValue::Unrelated
            || assigned_vals
                .iter()
                .any(|(expr, _)| self.eval_ir(expr).state != ClientValue::Unrelated)
            || self
                .data
                .typed_client_vars
                .get(&bid)
                .cloned()
                .is_some_and(|h| self.hint_is_client(&h))
        {
            ResolvedBinding::Client(ClientSlot::unproven())
        } else {
            ResolvedBinding::Unrelated
        }
    }
}
