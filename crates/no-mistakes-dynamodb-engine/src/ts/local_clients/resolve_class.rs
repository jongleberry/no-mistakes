impl Resolver {
    fn resolve_all_classes(&mut self) {
        let mut class_spans: Vec<u32> = self.data.classes.keys().copied().collect();
        class_spans.sort_unstable();
        for &span in &class_spans {
            let field_keys: Vec<(bool, String)> = {
                let cls = &self.data.classes[&span];
                let mut keys: Vec<_> = cls.fields.keys().cloned().collect();
                keys.sort();
                keys
            };
            for (is_static, name) in field_keys {
                let slot = self.resolve_class_field(span, is_static, &name);
                self.class_fields.insert((span, is_static, name), slot);
            }
        }
        for &span in &class_spans {
            let method_keys: Vec<(bool, String)> = {
                let cls = &self.data.classes[&span];
                let mut keys: Vec<_> = cls.methods.keys().cloned().collect();
                keys.sort();
                keys
            };
            for (is_static, name) in method_keys {
                let binding = self.resolve_class_method(span, is_static, &name);
                self.class_methods.insert((span, is_static, name), binding);
            }
        }
    }

    fn resolve_class_field(&mut self, class_span: u32, is_static: bool, name: &str) -> ClientSlot {
        let cache_key = (class_span, is_static, name.to_owned());
        if let Some(done) = self.class_fields.get(&cache_key) {
            return done.clone();
        }
        if !self.visiting_fields.insert(cache_key.clone()) {
            self.cycle_hit = true;
            return ClientSlot::unrelated();
        }
        let result = self.compute_class_field(class_span, is_static, name);
        self.visiting_fields.remove(&cache_key);
        self.class_fields.insert(cache_key, result.clone());
        result
    }

    fn collect_ext_field_writes(
        &self,
        cbid: u32,
        is_static: bool,
        name: &str,
        is_private_ident: bool,
        writes: &mut Vec<super::collect::ClassFieldWrite>,
        ts_invalidated: &mut bool,
    ) {
        let targets: Vec<u32> = if is_static {
            vec![cbid]
        } else {
            self.data
                .class_instances
                .iter()
                .filter_map(|(&ib, &(_, cb))| (cb == cbid).then_some(ib))
                .collect()
        };
        for tb in targets {
            if self.data.class_ref_invalidated.contains(&tb) {
                *ts_invalidated = true;
            }
            if let Some(ext) = self.data.class_ref_writes.get(&tb) {
                for (wname, wpriv, w) in ext {
                    if wname == name && *wpriv == is_private_ident {
                        writes.push(w.clone());
                    }
                }
            }
        }
    }

    fn compute_class_field(&mut self, class_span: u32, is_static: bool, name: &str) -> ClientSlot {
        let Some(cls) = self.data.classes.get(&class_span) else { return ClientSlot::unrelated() };
        let Some(field) = cls.fields.get(&(is_static, name.to_owned())) else { return ClientSlot::unrelated() };
        let (class_bid, is_private_ident, init, type_hint) =
            (cls.class_bid, field.is_private_ident, field.init.clone(), field.type_hint.clone());
        let mut writes = field.writes.clone();
        let mut ts_invalidated = cls.ts_private_invalidated;
        if let Some(cbid) = class_bid {
            self.collect_ext_field_writes(cbid, is_static, name, is_private_ident, &mut writes, &mut ts_invalidated);
        }
        let eligible = !self.data.has_eval_or_with && (is_private_ident || !ts_invalidated);
        let mut may_hold_client = self.hint_is_client(&type_hint);
        let mut saw_any = false;
        let mut starts_absent = false;
        let mut ok = eligible;
        let mut wrapper_agree: Option<Option<String>> = None;
        let mut promised_agree: Option<bool> = None;

        if matches!(init, ClientIr::Absence) {
            starts_absent = true;
        } else {
            let slot = self.eval_ir(&init);
            if slot.state == ClientValue::Client {
                saw_any = true;
                may_hold_client = true;
                promised_agree = Some(slot.promised);
                merge_wrapper(&mut wrapper_agree, slot.wrapper);
            } else {
                ok = false;
                may_hold_client |= self.ir_may_hold_client_evidence(&init);
            }
        }

        for w in &writes {
            if w.unsafe_op {
                ok = false;
                continue;
            }
            let effective_ir = self.effective_write_ir(w.value.as_ref(), w.reaching.as_ref());
            let Some(ir) = effective_ir else {
                ok = false;
                continue;
            };
            let slot = self.eval_ir(ir);
            if slot.state == ClientValue::Client {
                saw_any = true;
                may_hold_client = true;
                match promised_agree {
                    None => promised_agree = Some(slot.promised),
                    Some(prev) if prev != slot.promised => ok = false,
                    Some(_) => {}
                }
                merge_wrapper(&mut wrapper_agree, slot.wrapper);
            } else {
                ok = false;
                may_hold_client |= self.ir_may_hold_client_evidence(ir);
            }
        }

        if ok && saw_any {
            let promised = promised_agree.unwrap_or(false);
            let wrapper = wrapper_agree.flatten();
            self.monotonic_class_fields
                .insert((class_span, is_static, name.to_owned()));
            if starts_absent {
                ClientSlot::maybe_with(wrapper, promised)
            } else {
                ClientSlot::client_with(wrapper, promised)
            }
        } else if may_hold_client {
            ClientSlot::unproven()
        } else {
            ClientSlot::unrelated()
        }
    }

    fn resolve_class_method(&mut self, class_span: u32, is_static: bool, name: &str) -> ResolvedBinding {
        let Some(cls) = self.data.classes.get(&class_span) else { return ResolvedBinding::Unrelated };
        let Some(decl) = cls.methods.get(&(is_static, name.to_owned())) else {
            return ResolvedBinding::Unrelated;
        };
        let (is_async, is_generator, flow_body, return_exprs, ret_hint) = (
            decl.is_async, decl.is_generator, decl.flow_body.clone(),
            decl.return_exprs.clone(), decl.return_type_hint.clone(),
        );
        if !is_generator && !self.data.has_eval_or_with {
            if let Some(stmts) = flow_body.as_deref() {
                if let Some((wrapper, promised)) = self.eval_factory_flow(stmts, is_async) {
                    return ResolvedBinding::Factory { wrapper, promised };
                }
            }
        }
        if self.hint_is_client(&ret_hint)
            || return_exprs.iter().any(|e| self.eval_ir(e).state != ClientValue::Unrelated)
        {
            ResolvedBinding::UnprovenFactory
        } else {
            ResolvedBinding::Unrelated
        }
    }

    fn effective_write_ir<'a>(
        &self,
        value: Option<&'a ClientIr>,
        reaching: Option<&'a (u32, ClientIr)>,
    ) -> Option<&'a ClientIr> {
        if let Some((bid, ir)) = reaching {
            if !self.data.has_eval_or_with && !self.data.captured_mutated.contains(bid) {
                return Some(ir);
            }
        }
        value
    }
}
