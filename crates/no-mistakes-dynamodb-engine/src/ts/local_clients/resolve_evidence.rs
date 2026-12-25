impl Resolver {
    fn hint_is_client(&mut self, hint: &TypeHint) -> bool {
        if hint.definite {
            return true;
        }
        for &bid in &hint.typeof_bindings {
            if let Some(ResolvedBinding::Client(slot)) = self.resolve(bid) {
                if slot.state != ClientValue::Unrelated {
                    return true;
                }
            } else if self
                .data
                .typed_client_vars
                .get(&bid)
                .is_some_and(|h| h.definite)
            {
                return true;
            }
        }
        false
    }

    fn resolve_typed_client_arrays(&mut self) -> FxHashSet<u32> {
        let mut out = FxHashSet::default();
        let pairs: Vec<(u32, TypeHint)> = self
            .data
            .typed_client_arrays
            .iter()
            .map(|(&b, h)| (b, h.clone()))
            .collect();
        for (b, h) in pairs {
            if self.hint_is_client(&h) {
                out.insert(b);
            }
        }
        out
    }

    fn resolve_cast_client_spans(&mut self) -> FxHashSet<u32> {
        let mut out = FxHashSet::default();
        let pairs: Vec<(u32, TypeHint)> = self
            .data
            .cast_client_hints
            .iter()
            .map(|(&s, h)| (s, h.clone()))
            .collect();
        for (s, h) in pairs {
            if self.hint_is_client(&h) {
                out.insert(s);
            }
        }
        out
    }

    fn ir_may_hold_client_evidence(&mut self, ir: &ClientIr) -> bool {
        match ir {
            ClientIr::Ident(bid) if self.data.evidenced_client_bindings.contains(bid) => true,
            ClientIr::CallIdent { callee, .. }
                if self.evidenced_client_factories.contains(callee) =>
            {
                true
            }
            ClientIr::Spread(inner) => match inner.as_ref() {
                ClientIr::Ident(bid) => self
                    .data
                    .typed_client_arrays
                    .get(bid)
                    .cloned()
                    .is_some_and(|h| self.hint_is_client(&h)),
                _ => self.ir_may_hold_client_evidence(inner),
            },
            _ => self.eval_ir(ir).state != ClientValue::Unrelated,
        }
    }

    fn eval_passthrough_args(
        &mut self,
        args: &[ClientIr],
        param_indices: &[usize],
        rest_from: Option<usize>,
    ) -> ClientSlot {
        let hit = args.iter().enumerate().any(|(i, arg)| {
            let matches_param = param_indices.contains(&i)
                || rest_from.is_some_and(|start| i >= start)
                || matches!(arg, ClientIr::Spread(_));
            matches_param && self.ir_may_hold_client_evidence(arg)
        });
        if hit {
            ClientSlot::unproven()
        } else {
            ClientSlot::unrelated()
        }
    }

    fn entries_may_hold_client(
        &mut self,
        src: &EntriesIr,
        seen: &mut FxHashSet<u32>,
        depth: usize,
    ) -> bool {
        if depth >= 8 {
            return false;
        }
        match src {
            EntriesIr::TypeHint(h) => self.hint_is_client(h),
            EntriesIr::ArrayValues(vals) | EntriesIr::CallbackValues(vals) => {
                vals.iter().any(|v| self.ir_may_hold_client_evidence(v))
            }
            EntriesIr::MapEntries(bid) => {
                self.data
                    .typed_client_maps
                    .get(bid)
                    .cloned()
                    .is_some_and(|h| self.hint_is_client(&h))
                    || matches!(
                        self.resolve(*bid),
                        Some(ResolvedBinding::Map { .. } | ResolvedBinding::UnprovenMap)
                    )
            }
            EntriesIr::ObjectEntries(ir) => self.object_entries_may_hold_client(ir),
            EntriesIr::Expr(ir) => self.entries_expr_may_hold_client(ir, seen, depth + 1),
        }
    }

    fn object_entries_may_hold_client(&mut self, ir: &ClientIr) -> bool {
        match ir {
            ClientIr::Ident(bid) => {
                self.data
                    .typed_client_records
                    .get(bid)
                    .cloned()
                    .is_some_and(|h| self.hint_is_client(&h))
                    || matches!(
                        self.resolve(*bid),
                        Some(ResolvedBinding::Object(_) | ResolvedBinding::UnprovenObject)
                    )
            }
            ClientIr::InlineObj(entries) => {
                entries.iter().any(|e| self.inline_entry_has_client(e))
            }
            ClientIr::CallIdent { callee, .. } => self
                .data
                .typed_client_records
                .get(callee)
                .cloned()
                .is_some_and(|h| self.hint_is_client(&h)),
            _ => false,
        }
    }

}

include!("resolve_passthrough.rs");
include!("resolve_propagate.rs");
