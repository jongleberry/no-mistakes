impl Resolver {
    fn resolve_object(&mut self, bid: u32) -> ResolvedBinding {
        let (is_const, has_bad_write, init_props, writes) = {
            let decl = &self.data.objects[&bid];
            let init_props = decl
                .init_props
                .iter()
                .map(|p| match p {
                    ObjInitProp::Spread(m) => ObjInitProp::Spread(m.clone()),
                    ObjInitProp::Method(k) => ObjInitProp::Method(k.clone()),
                    ObjInitProp::Data { key, value, mentions } => {
                        ObjInitProp::Data { key: key.clone(), value: value.clone(), mentions: mentions.clone() }
                    }
                })
                .collect::<Vec<_>>();
            let writes = decl
                .writes
                .iter()
                .map(|w| super::collect::ObjectWrite {
                    prop: w.prop.clone(),
                    value: w.value.clone(),
                    mentions: w.mentions.clone(),
                    safe_op: w.safe_op,
                    is_delete: w.is_delete,
                })
                .collect::<Vec<_>>();
            (decl.is_const, decl.has_bad_write, init_props, writes)
        };
        let mut valid = is_const
            && self.single_stable(bid)
            && !self.data.exported.contains(&bid)
            && !self.data.escaped.contains(&bid)
            && !has_bad_write;
        let mut obj = ResolvedObject {
            static_props: FxHashMap::default(),
            static_non_client: FxHashSet::default(),
            homogeneous: true,
            homogeneous_wrapper: None,
            has_dynamic_writes: false,
            has_any_client: false,
        };
        let mut wrapper_agree: Option<Option<String>> = None;
        let mut mentions = false;
        self.apply_object_init(&init_props, &mut obj, &mut valid, &mut wrapper_agree, &mut mentions);
        self.apply_object_writes(&writes, &mut obj, &mut valid, &mut wrapper_agree, &mut mentions);
        if !valid {
            return if mentions || obj.has_any_client {
                ResolvedBinding::UnprovenObject
            } else {
                ResolvedBinding::Unrelated
            };
        }
        if !obj.has_any_client {
            return ResolvedBinding::Unrelated;
        }
        obj.homogeneous_wrapper = if obj.homogeneous { wrapper_agree.flatten() } else { None };
        ResolvedBinding::Object(obj)
    }

    fn apply_object_init(
        &mut self,
        init_props: &[ObjInitProp],
        obj: &mut ResolvedObject,
        valid: &mut bool,
        wrapper_agree: &mut Option<Option<String>>,
        mentions: &mut bool,
    ) {
        for prop in init_props {
            match prop {
                ObjInitProp::Spread(m) => {
                    *valid = false;
                    *mentions |= self.mentions_client(m);
                }
                ObjInitProp::Method(key) => {
                    obj.homogeneous = false;
                    if let Some(k) = key {
                        obj.static_props.remove(k);
                    }
                }
                ObjInitProp::Data { key, value, mentions: prop_mentions } => {
                    let slot = self.eval_ir(value);
                    let client_ish = slot.state != ClientValue::Unrelated || self.mentions_client(prop_mentions);
                    *mentions |= client_ish;
                    let Some(k) = key else {
                        obj.homogeneous = false;
                        if client_ish {
                            obj.has_any_client = true;
                            *valid &= slot.state == ClientValue::Client;
                        }
                        continue;
                    };
                    if slot.state == ClientValue::Client {
                        obj.has_any_client = true;
                        merge_wrapper(wrapper_agree, slot.wrapper.clone());
                        obj.static_non_client.remove(k);
                        obj.static_props.insert(k.clone(), slot);
                    } else {
                        obj.homogeneous = false;
                        if client_ish {
                            obj.has_any_client = true;
                            obj.static_non_client.remove(k);
                            obj.static_props.insert(k.clone(), ClientSlot::unproven());
                        } else {
                            obj.static_props.remove(k);
                            obj.static_non_client.insert(k.clone());
                        }
                    }
                }
            }
        }
    }

    fn apply_object_writes(
        &mut self,
        writes: &[super::collect::ObjectWrite],
        obj: &mut ResolvedObject,
        valid: &mut bool,
        wrapper_agree: &mut Option<Option<String>>,
        mentions: &mut bool,
    ) {
        for write in writes {
            if write.is_delete || !write.safe_op {
                obj.homogeneous = false;
                match &write.prop {
                    Some(k) if obj.static_props.contains_key(k) => {
                        obj.static_props.insert(k.clone(), ClientSlot::unproven());
                        obj.has_any_client = true;
                    }
                    None => *valid = false,
                    _ => {}
                }
                continue;
            }
            let Some(val) = &write.value else {
                *valid = false;
                continue;
            };
            let slot = self.eval_ir(val);
            let client_ish = slot.state != ClientValue::Unrelated || self.mentions_client(&write.mentions);
            *mentions |= client_ish;
            if let Some(k) = &write.prop {
                if slot.state == ClientValue::Client {
                    obj.has_any_client = true;
                    merge_wrapper(wrapper_agree, slot.wrapper.clone());
                    obj.static_non_client.remove(k);
                    obj.static_props
                        .entry(k.clone())
                        .or_insert_with(|| ClientSlot::maybe_with_wrapper(slot.wrapper));
                } else {
                    obj.homogeneous = false;
                    if obj.static_props.contains_key(k) || client_ish {
                        obj.has_any_client = true;
                        obj.static_non_client.remove(k);
                        obj.static_props.insert(k.clone(), ClientSlot::unproven());
                    }
                }
            } else if slot.state == ClientValue::Client {
                obj.has_dynamic_writes = true;
                obj.has_any_client = true;
                merge_wrapper(wrapper_agree, slot.wrapper);
            } else {
                *valid = false;
            }
        }
    }
}
