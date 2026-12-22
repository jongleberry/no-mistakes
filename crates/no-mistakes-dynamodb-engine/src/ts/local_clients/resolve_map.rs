fn merge_wrapper(acc: &mut Option<Option<String>>, next: Option<String>) {
    match acc {
        None => *acc = Some(next),
        Some(prev) if *prev != next => *prev = None,
        Some(_) => {}
    }
}

impl Resolver {
    fn resolve_map(&mut self, bid: u32) -> ResolvedBinding {
        let (is_const, mut init_ok, init_values, init_sources, type_hint, sets) = {
            let decl = &self.data.maps[&bid];
            (
                decl.is_const,
                decl.init_ok,
                decl.init_values.clone(),
                decl.init_sources.clone(),
                decl.type_hint.clone(),
                decl.sets
                    .iter()
                    .map(|s| (s.value.clone(), s.reaching.clone(), s.valid_shape))
                    .collect::<Vec<_>>(),
            )
        };
        let eligible = is_const
            && self.single_stable(bid)
            && !self.data.exported.contains(&bid)
            && !self.data.escaped.contains(&bid);
        let mut saw_any = false;
        let mut seen = FxHashSet::default();
        seen.insert(bid);
        let mut may_hold_client = self.hint_is_client(&type_hint)
            || self.data.evidenced_client_maps.contains(&bid)
            || init_sources
                .iter()
                .any(|src| self.entries_may_hold_client(src, &mut seen, 0));
        let mut wrapper_agree: Option<Option<String>> = None;
        let mut promised_agree: Option<bool> = None;
        for val in &init_values {
            let slot = self.eval_ir(val);
            if slot.state == ClientValue::Client {
                saw_any = true;
                may_hold_client = true;
                match promised_agree {
                    None => promised_agree = Some(slot.promised),
                    Some(prev) if prev != slot.promised => init_ok = false,
                    Some(_) => {}
                }
                merge_wrapper(&mut wrapper_agree, slot.wrapper);
            } else {
                init_ok = false;
                may_hold_client |= self.ir_may_hold_client_evidence(val);
            }
        }
        let mut sets_ok = true;
        for (val, reaching, valid_shape) in &sets {
            let Some(ir) = self.effective_write_ir(val.as_ref(), reaching.as_ref()) else {
                sets_ok = false;
                continue;
            };
            let slot = self.eval_ir(ir);
            if *valid_shape && slot.state == ClientValue::Client {
                saw_any = true;
                may_hold_client = true;
                match promised_agree {
                    None => promised_agree = Some(slot.promised),
                    Some(prev) if prev != slot.promised => sets_ok = false,
                    Some(_) => {}
                }
                merge_wrapper(&mut wrapper_agree, slot.wrapper);
            } else {
                sets_ok = false;
                may_hold_client |= self.ir_may_hold_client_evidence(ir);
            }
        }
        if eligible && init_ok && sets_ok && saw_any {
            ResolvedBinding::Map {
                wrapper: wrapper_agree.flatten(),
                promised: promised_agree.unwrap_or(false),
            }
        } else if may_hold_client {
            ResolvedBinding::UnprovenMap
        } else {
            ResolvedBinding::Unrelated
        }
    }
}
