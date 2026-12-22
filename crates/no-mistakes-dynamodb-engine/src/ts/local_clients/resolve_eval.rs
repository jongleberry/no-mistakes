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
            ClientIr::Await(inner) => {
                if self.eval_ir(inner).state != ClientValue::Unrelated {
                    ClientSlot::unproven()
                } else {
                    ClientSlot::unrelated()
                }
            }
            ClientIr::CallIdent {
                callee,
                optional,
                args,
            } => match self.resolve(*callee) {
                Some(ResolvedBinding::Factory(w)) => {
                    ClientSlot::client_with_wrapper(w).downgrade_optional(*optional)
                }
                Some(ResolvedBinding::PassThroughFactory {
                    param_indices,
                    rest_from,
                }) => self.eval_passthrough_args(args, &param_indices, rest_from),
                Some(ResolvedBinding::UnprovenFactory) => ClientSlot::unproven(),
                _ => ClientSlot::unrelated(),
            },
            ClientIr::Spread(inner) => self.eval_ir(inner),
            ClientIr::CastClient(inner, hint) => {
                let slot = self.eval_ir(inner);
                if slot.state == ClientValue::Unrelated && self.hint_is_client(hint) {
                    ClientSlot::unproven()
                } else {
                    slot
                }
            }
            ClientIr::MapGet { map } => match self.resolve(*map) {
                Some(ResolvedBinding::Map(w)) => ClientSlot::maybe_with_wrapper(w),
                Some(ResolvedBinding::UnprovenMap) => ClientSlot::unproven(),
                _ => ClientSlot::unrelated(),
            },
            ClientIr::Member { obj, key, optional } => {
                self.eval_ir_member(obj, key.as_deref(), *optional)
            }
            ClientIr::InlineObj(_) | ClientIr::Absence | ClientIr::Other => ClientSlot::unrelated(),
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
            ClientIr::InlineObj(entries) => self.eval_inline_entries(entries, key, optional),
            _ => ClientSlot::unrelated(),
        }
    }

    fn eval_inline_entries(
        &mut self,
        entries: &[InlineObjEntry],
        key: Option<&str>,
        optional: bool,
    ) -> ClientSlot {
        let Some(k) = key else {
            return if entries.iter().any(|e| self.inline_entry_has_client(e)) {
                ClientSlot::unproven()
            } else {
                ClientSlot::unrelated()
            };
        };
        let mut matched = ClientSlot::unrelated();
        for entry in entries {
            matched = self.step_inline_entry(matched, entry, k);
        }
        matched.downgrade_optional(optional)
    }

    fn step_inline_entry(
        &mut self,
        matched: ClientSlot,
        entry: &InlineObjEntry,
        k: &str,
    ) -> ClientSlot {
        match entry {
            InlineObjEntry::Prop { key: Some(n), value } if n == k => self.eval_ir(value),
            InlineObjEntry::Prop { key: None, value } => matched.join(&self.eval_ir(value)),
            InlineObjEntry::Method(Some(n)) if n == k => ClientSlot::unrelated(),
            InlineObjEntry::Method(None) => matched.join(&ClientSlot::unrelated()),
            InlineObjEntry::Getter { key: Some(n), returns } if n == k => {
                if self.any_ir_client(returns) {
                    ClientSlot::unproven()
                } else {
                    ClientSlot::unrelated()
                }
            }
            InlineObjEntry::Getter { key: None, returns } => {
                if self.any_ir_client(returns) {
                    ClientSlot::unproven()
                } else {
                    matched.join(&ClientSlot::unrelated())
                }
            }
            InlineObjEntry::Spread(ir) => {
                if self.spread_may_hold_client(ir) {
                    ClientSlot::unproven()
                } else {
                    matched.join(&ClientSlot::unrelated())
                }
            }
            _ => matched,
        }
    }

    fn any_ir_client(&mut self, list: &[ClientIr]) -> bool {
        list.iter()
            .any(|ir| self.eval_ir(ir).state != ClientValue::Unrelated)
    }

    fn inline_entry_has_client(&mut self, entry: &InlineObjEntry) -> bool {
        match entry {
            InlineObjEntry::Prop { value, .. } => self.eval_ir(value).state != ClientValue::Unrelated,
            InlineObjEntry::Getter { returns, .. } => self.any_ir_client(returns),
            InlineObjEntry::Spread(ir) => self.spread_may_hold_client(ir),
            InlineObjEntry::Method(_) => false,
        }
    }

    fn spread_may_hold_client(&mut self, ir: &ClientIr) -> bool {
        match ir {
            ClientIr::Ident(bid) => match self.resolve(*bid) {
                Some(ResolvedBinding::Object(_) | ResolvedBinding::UnprovenObject) => true,
                Some(ResolvedBinding::Client(slot)) => slot.state != ClientValue::Unrelated,
                _ => false,
            },
            ClientIr::InlineObj(entries) => entries.iter().any(|e| self.inline_entry_has_client(e)),
            ClientIr::Cond(a, b) | ClientIr::Coalesce(a, b) => {
                self.spread_may_hold_client(a) || self.spread_may_hold_client(b)
            }
            ClientIr::And(r) | ClientIr::NonNull(r) => self.spread_may_hold_client(r),
            _ => false,
        }
    }
}