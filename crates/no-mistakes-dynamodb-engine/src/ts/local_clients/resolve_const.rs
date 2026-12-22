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
                res @ (ResolvedBinding::Factory(_)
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

    fn resolve_unstable_const(
        &mut self,
        bid: u32,
        alias_target: Option<u32>,
        value: &ClientIr,
    ) -> ResolvedBinding {
        if let Some(target) = alias_target {
            match self.resolve(target) {
                Some(
                    ResolvedBinding::Factory(_)
                    | ResolvedBinding::PassThroughFactory { .. }
                    | ResolvedBinding::UnprovenFactory,
                ) => return ResolvedBinding::UnprovenFactory,
                Some(ResolvedBinding::Map(_) | ResolvedBinding::UnprovenMap) => {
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
        let assigned_vals = self
            .data
            .assigned_values
            .get(&bid)
            .cloned()
            .unwrap_or_default();
        if self.eval_ir(value).state != ClientValue::Unrelated
            || assigned_vals
                .iter()
                .any(|expr| self.eval_ir(expr).state != ClientValue::Unrelated)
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
