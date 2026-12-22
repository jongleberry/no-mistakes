impl Resolver {
    fn eval_ir_method_call(&mut self, obj: &ClientIr, name: &str, optional: bool) -> ClientSlot {
        let target = match obj {
            ClientIr::ThisClass { class_span, is_static } => Some((*class_span, *is_static)),
            ClientIr::Ident(bid) => match self.resolve(*bid) {
                Some(ResolvedBinding::Class(span)) => Some((span, true)),
                Some(ResolvedBinding::ClassInstance(span)) => Some((span, false)),
                _ => None,
            },
            _ => None,
        };
        let Some((class_span, is_static)) = target else { return ClientSlot::unrelated() };
        let binding = self
            .class_methods
            .get(&(class_span, is_static, name.to_owned()))
            .cloned()
            .unwrap_or_else(|| self.resolve_class_method(class_span, is_static, name));
        match binding {
            ResolvedBinding::Factory { wrapper, promised } => {
                ClientSlot::client_with(wrapper, promised).downgrade_optional(optional)
            }
            ResolvedBinding::UnprovenFactory => ClientSlot::unproven(),
            _ => ClientSlot::unrelated(),
        }
    }

    fn eval_ir_private_field(
        &mut self,
        obj: &ClientIr,
        name: &str,
        optional: bool,
        env: &FxHashMap<super::flow_ir::FlowKey, ClientSlot>,
    ) -> ClientSlot {
        let target = match obj {
            ClientIr::ThisClass { class_span, is_static } => Some((*class_span, *is_static)),
            ClientIr::Ident(bid) => match self.resolve(*bid) {
                Some(ResolvedBinding::Class(span)) => Some((span, true)),
                _ => None,
            },
            _ => None,
        };
        let Some((class_span, is_static)) = target else { return ClientSlot::unrelated() };
        let key = super::flow_ir::FlowKey::ClassField { class_span, is_static, name: name.to_owned() };
        if let Some(slot) = env.get(&key) {
            return slot.clone().downgrade_optional(optional);
        }
        self.resolve_class_field(class_span, is_static, name).downgrade_optional(optional)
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
            InlineObjEntry::Prop { value, .. } => {
                self.eval_ir(value).state != ClientValue::Unrelated
            }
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
