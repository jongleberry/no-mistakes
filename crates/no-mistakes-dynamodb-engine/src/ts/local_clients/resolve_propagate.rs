impl Resolver {
    fn entries_expr_may_hold_client(
        &mut self,
        ir: &ClientIr,
        seen: &mut FxHashSet<u32>,
        depth: usize,
    ) -> bool {
        match ir {
            ClientIr::Ident(bid) => {
                if self
                    .data
                    .typed_client_maps
                    .get(bid)
                    .cloned()
                    .is_some_and(|h| self.hint_is_client(&h))
                    || self
                        .data
                        .typed_client_entries
                        .get(bid)
                        .cloned()
                        .is_some_and(|h| self.hint_is_client(&h))
                    || matches!(
                        self.resolve(*bid),
                        Some(ResolvedBinding::Map { .. } | ResolvedBinding::UnprovenMap)
                    )
                {
                    return true;
                }
                if seen.insert(*bid) {
                    let local = self.data.local_entries.get(bid).cloned().unwrap_or_default();
                    return local
                        .iter()
                        .any(|s| self.entries_may_hold_client(s, seen, depth));
                }
                false
            }
            ClientIr::CallIdent { callee, args, .. } => {
                if self
                    .data
                    .typed_client_entries
                    .get(callee)
                    .cloned()
                    .is_some_and(|h| self.hint_is_client(&h))
                    || self
                        .data
                        .typed_client_maps
                        .get(callee)
                        .cloned()
                        .is_some_and(|h| self.hint_is_client(&h))
                {
                    return true;
                }
                if let Some(ResolvedBinding::PassThroughFactory {
                    param_indices,
                    rest_from,
                }) = self.resolve(*callee)
                {
                    return args.iter().enumerate().any(|(i, a)| {
                        (param_indices.contains(&i) || rest_from.is_some_and(|s| i >= s))
                            && self.entries_expr_may_hold_client(a, seen, depth + 1)
                    });
                }
                if seen.insert(*callee) {
                    let rets = self
                        .data
                        .fn_return_entries
                        .get(callee)
                        .cloned()
                        .unwrap_or_default();
                    return rets
                        .iter()
                        .any(|s| self.entries_may_hold_client(s, seen, depth));
                }
                false
            }
            ClientIr::Cond(a, b) | ClientIr::Coalesce(a, b) => {
                self.entries_expr_may_hold_client(a, seen, depth + 1)
                    || self.entries_expr_may_hold_client(b, seen, depth + 1)
            }
            ClientIr::And(r)
            | ClientIr::NonNull(r)
            | ClientIr::Await(r)
            | ClientIr::CastClient(r, _) => self.entries_expr_may_hold_client(r, seen, depth + 1),
            _ => false,
        }
    }

    fn propagate_use_evidence(&mut self) -> bool {
        let mut changed = false;
        let arg_uses = self.data.call_arg_uses.clone();
        for u in arg_uses {
            let hint = self
                .data
                .factories
                .get(&u.callee)
                .and_then(|f| f.params.get(u.arg_index))
                .map(|p| p.type_hint.clone());
            if hint.is_some_and(|h| self.hint_is_client(&h)) {
                changed |= self.mark_use_target(&u.target);
            }
        }
        let targets = self.data.use_targets.clone();
        for (hint, target) in &targets {
            if hint.as_ref().is_none_or(|h| self.hint_is_client(h)) {
                changed |= self.mark_use_target(target);
            }
        }
        let evidenced: Vec<u32> = self
            .data
            .evidenced_client_bindings
            .iter()
            .copied()
            .collect();
        for bid in evidenced {
            if let Some(&map_bid) = self.data.map_iter_vars.get(&bid) {
                changed |= self.data.evidenced_client_maps.insert(map_bid);
            }
            let init = self.data.const_inits.get(&bid).map(|c| c.value.clone());
            let assigned = self
                .data
                .assigned_values
                .get(&bid)
                .cloned()
                .unwrap_or_default();
            for ir in init
                .into_iter()
                .chain(assigned.into_iter().map(|(ir, _)| ir))
            {
                changed |= self.mark_use_ir(&ir);
            }
        }
        changed
    }

    fn mark_use_target(&mut self, target: &ClientUseTarget) -> bool {
        match target {
            ClientUseTarget::Map(m) => self.data.evidenced_client_maps.insert(*m),
            ClientUseTarget::Binding(b) => self.data.evidenced_client_bindings.insert(*b),
            ClientUseTarget::Call { callee, args } => {
                if let Some(ResolvedBinding::PassThroughFactory {
                    param_indices,
                    rest_from,
                }) = self.resolved.get(callee).cloned()
                {
                    let mut changed = false;
                    for (i, a) in args.iter().enumerate() {
                        if param_indices.contains(&i) || rest_from.is_some_and(|s| i >= s) {
                            changed |= self.mark_use_target(a);
                        }
                    }
                    changed
                } else if self.data.factories.contains_key(callee) {
                    self.evidenced_client_factories.insert(*callee)
                } else {
                    false
                }
            }
            ClientUseTarget::None => false,
        }
    }

    fn mark_use_ir(&mut self, ir: &ClientIr) -> bool {
        match ir {
            ClientIr::Ident(b) => self.data.evidenced_client_bindings.insert(*b),
            ClientIr::MapGet { map, .. } => self.data.evidenced_client_maps.insert(*map),
            ClientIr::CallIdent { callee, args, .. } => {
                if let Some(ResolvedBinding::PassThroughFactory {
                    param_indices,
                    rest_from,
                }) = self.resolved.get(callee).cloned()
                {
                    let mut changed = false;
                    for (i, a) in args.iter().enumerate() {
                        if param_indices.contains(&i) || rest_from.is_some_and(|s| i >= s) {
                            changed |= self.mark_use_ir(a);
                        }
                    }
                    changed
                } else if self.data.factories.contains_key(callee) {
                    self.evidenced_client_factories.insert(*callee)
                } else {
                    false
                }
            }
            ClientIr::NonNull(i) | ClientIr::Await(i) | ClientIr::CastClient(i, _) => {
                self.mark_use_ir(i)
            }
            _ => false,
        }
    }
}
