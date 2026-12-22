impl Resolver {
    fn eval_ir(&mut self, ir: &ClientIr) -> ClientSlot {
        match ir {
            ClientIr::SdkClient => ClientSlot::sdk_client(),
            ClientIr::MaybeSdkClient => ClientSlot::maybe_with_wrapper(None),
            ClientIr::Wrapper(name) => ClientSlot::wrapper(name.clone()),
            ClientIr::Ident(bid) => match self.resolve(*bid) {
                Some(ResolvedBinding::Client(slot)) => slot,
                _ => ClientSlot::unrelated(),
            },
            ClientIr::NonNull(inner) => self.eval_ir(inner).non_null(),
            ClientIr::Await(inner, mentions) => {
                if self.eval_ir(inner).state != ClientValue::Unrelated || self.mentions_client(mentions) {
                    ClientSlot::unproven()
                } else {
                    ClientSlot::unrelated()
                }
            }
            ClientIr::CallIdent { callee, optional } => match self.resolve(*callee) {
                Some(ResolvedBinding::Factory(w)) => {
                    ClientSlot::client_with_wrapper(w).downgrade_optional(*optional)
                }
                Some(ResolvedBinding::UnprovenFactory) => ClientSlot::unproven(),
                _ => ClientSlot::unrelated(),
            },
            ClientIr::MapGet { map } => match self.resolve(*map) {
                Some(ResolvedBinding::Map(w)) => ClientSlot::maybe_with_wrapper(w),
                Some(ResolvedBinding::UnprovenMap) => ClientSlot::unproven(),
                _ => ClientSlot::unrelated(),
            },
            ClientIr::Member { obj, key, optional } => self.eval_ir_member(obj, key.as_deref(), *optional),
            ClientIr::InlineObj(_) | ClientIr::Other => ClientSlot::unrelated(),
            ClientIr::Coalesce(l, r) => self.eval_ir(l).coalesce(self.eval_ir(r)),
            ClientIr::Cond(c, a) => self.eval_ir(c).join(&self.eval_ir(a)),
            ClientIr::And(r) => {
                if self.eval_ir(r).state != ClientValue::Unrelated {
                    ClientSlot::unproven()
                } else {
                    ClientSlot::unrelated()
                }
            }
        }
    }

    fn eval_ir_member(&mut self, obj: &ClientIr, key: Option<&str>, optional: bool) -> ClientSlot {
        match obj {
            ClientIr::Ident(bid) => match self.resolve(*bid) {
                Some(ResolvedBinding::Object(resolved)) => eval_object_slot(&resolved, key, optional),
                Some(ResolvedBinding::UnprovenObject) => ClientSlot::unproven(),
                _ => ClientSlot::unrelated(),
            },
            ClientIr::InlineObj(entries) => {
                let Some(k) = key else { return ClientSlot::unrelated() };
                let mut matched = ClientSlot::unrelated();
                for (ek, ev) in entries {
                    match ek {
                        Some(name) if name == k => matched = self.eval_ir(ev),
                        None => matched = ClientSlot::unrelated(),
                        Some(_) => {}
                    }
                }
                matched.downgrade_optional(optional)
            }
            _ => ClientSlot::unrelated(),
        }
    }

    fn mentions_client(&self, mentions: &MentionSet) -> bool {
        let mut seen = FxHashSet::default();
        self.mentions_inner(mentions, &mut seen)
    }

    fn mentions_inner(&self, mentions: &MentionSet, seen: &mut FxHashSet<u32>) -> bool {
        mentions.direct || mentions.bids.iter().any(|&bid| self.bid_mentions(bid, seen))
    }

    fn bid_mentions(&self, bid: u32, seen: &mut FxHashSet<u32>) -> bool {
        if let Some(res) = self.resolved.get(&bid) {
            return !matches!(res, ResolvedBinding::Unrelated);
        }
        if !seen.insert(bid) {
            return false;
        }
        if let Some(f) = self.data.factories.get(&bid) {
            return self.mentions_inner(&f.mentions, seen);
        }
        if let Some(m) = self.data.maps.get(&bid) {
            return self.mentions_inner(&m.init_mentions, seen)
                || m.sets.iter().any(|s| self.mentions_inner(&s.mentions, seen));
        }
        if let Some(o) = self.data.objects.get(&bid) {
            let init_hit = o.init_props.iter().any(|p| match p {
                ObjInitProp::Spread(m) | ObjInitProp::Data { mentions: m, .. } => self.mentions_inner(m, seen),
                ObjInitProp::Method(_) => false,
            });
            return init_hit || o.writes.iter().any(|w| self.mentions_inner(&w.mentions, seen));
        }
        self.data.const_inits.get(&bid).is_some_and(|c| self.mentions_inner(&c.mentions, seen))
    }
}
