fn merge_wrapper(acc: &mut Option<Option<String>>, next: Option<String>) {
    match acc {
        None => *acc = Some(next),
        Some(prev) if *prev != next => *prev = None,
        Some(_) => {}
    }
}

impl Resolver {
    fn resolve_map(&mut self, bid: u32) -> ResolvedBinding {
        let (is_const, mut init_ok, init_values, init_mentions, sets) = {
            let decl = &self.data.maps[&bid];
            (
                decl.is_const,
                decl.init_ok,
                decl.init_values.clone(),
                decl.init_mentions.clone(),
                decl.sets
                    .iter()
                    .map(|s| (s.value.clone(), s.valid_shape, s.mentions.clone()))
                    .collect::<Vec<_>>(),
            )
        };
        let eligible = is_const
            && self.single_stable(bid)
            && !self.data.exported.contains(&bid)
            && !self.data.escaped.contains(&bid);
        let mut saw_any = false;
        let mut wrapper_agree: Option<Option<String>> = None;
        let mut mentions = self.mentions_client(&init_mentions);
        for val in &init_values {
            let slot = self.eval_ir(val);
            if slot.state == ClientValue::Client {
                saw_any = true;
                mentions = true;
                merge_wrapper(&mut wrapper_agree, slot.wrapper);
            } else {
                init_ok = false;
                mentions |= slot.state != ClientValue::Unrelated;
            }
        }
        let mut sets_ok = true;
        for (val, valid_shape, set_mentions) in &sets {
            mentions |= self.mentions_client(set_mentions);
            let Some(val) = val else {
                sets_ok = false;
                continue;
            };
            let slot = self.eval_ir(val);
            if *valid_shape && slot.state == ClientValue::Client {
                saw_any = true;
                mentions = true;
                merge_wrapper(&mut wrapper_agree, slot.wrapper);
            } else {
                sets_ok = false;
                mentions |= slot.state != ClientValue::Unrelated;
            }
        }
        if eligible && init_ok && sets_ok {
            ResolvedBinding::Map(if saw_any { wrapper_agree.flatten() } else { None })
        } else if mentions {
            ResolvedBinding::UnprovenMap
        } else {
            ResolvedBinding::Unrelated
        }
    }
}
