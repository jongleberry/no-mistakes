struct ObjAcc {
    obj: ResolvedObject,
    valid: bool,
    wrapper_agree: Option<Option<String>>,
    promised_agree: Option<bool>,
    safe_methods: FxHashSet<String>,
    static_absent: FxHashSet<String>,
}

impl Resolver {
    fn resolve_object(&mut self, bid: u32) -> ResolvedBinding {
        let (is_const, has_bad_write, init_props, writes) = {
            let decl = &self.data.objects[&bid];
            (
                decl.is_const,
                decl.has_bad_write,
                decl.init_props.clone(),
                decl.writes.clone(),
            )
        };
        let mut acc = ObjAcc {
            obj: ResolvedObject {
                static_props: FxHashMap::default(),
                static_non_client: FxHashSet::default(),
                homogeneous: true,
                homogeneous_wrapper: None,
                homogeneous_promised: false,
                has_dynamic_writes: false,
                has_any_client: false,
            },
            valid: is_const
                && self.single_stable(bid)
                && !self.data.exported.contains(&bid)
                && !self.data.escaped.contains(&bid)
                && !has_bad_write,
            wrapper_agree: None,
            promised_agree: None,
            safe_methods: FxHashSet::default(),
            static_absent: FxHashSet::default(),
        };
        self.apply_object_init(&init_props, &mut acc);
        self.apply_object_writes(&writes, &mut acc);
        acc.obj.static_non_client.extend(acc.static_absent.drain());
        if let Some(calls) = self.data.obj_method_calls.get(&bid) {
            if calls
                .iter()
                .any(|c| !c.as_deref().is_some_and(|k| acc.safe_methods.contains(k)))
            {
                acc.valid = false;
            }
        }
        if !acc.valid {
            return if acc.obj.has_any_client {
                ResolvedBinding::UnprovenObject
            } else {
                ResolvedBinding::Unrelated
            };
        }
        if !acc.obj.has_any_client {
            return ResolvedBinding::Unrelated;
        }
        acc.obj.homogeneous_wrapper = if acc.obj.homogeneous {
            acc.wrapper_agree.flatten()
        } else {
            None
        };
        acc.obj.homogeneous_promised = acc.obj.homogeneous && acc.promised_agree.unwrap_or(false);
        ResolvedBinding::Object(acc.obj)
    }

    fn apply_object_init(&mut self, init_props: &[ObjInitProp], acc: &mut ObjAcc) {
        for prop in init_props {
            match prop {
                ObjInitProp::Spread(ir) => {
                    acc.valid = false;
                    acc.safe_methods.clear();
                    if self.spread_may_hold_client(ir) {
                        acc.obj.has_any_client = true;
                    }
                }
                ObjInitProp::Method { key, this_safe } => {
                    acc.obj.homogeneous = false;
                    match key {
                        Some(k) => {
                            acc.obj.static_props.remove(k);
                            acc.obj.static_non_client.insert(k.clone());
                            if *this_safe {
                                acc.safe_methods.insert(k.clone());
                            } else {
                                acc.safe_methods.remove(k);
                            }
                        }
                        None => {
                            downgrade_static_props(&mut acc.obj);
                            acc.safe_methods.clear();
                        }
                    }
                }
                ObjInitProp::Getter {
                    key,
                    returns,
                    this_safe,
                } => self.apply_obj_getter(key.as_deref(), returns, *this_safe, acc),
                ObjInitProp::Setter { this_safe } => {
                    acc.obj.homogeneous = false;
                    if !*this_safe {
                        acc.valid = false;
                    }
                }
                ObjInitProp::Data {
                    key,
                    value,
                    this_safe_method,
                } => self.apply_obj_data(key.as_deref(), value, *this_safe_method, acc),
            }
        }
    }

    fn apply_obj_getter(
        &mut self,
        key: Option<&str>,
        returns: &[ClientIr],
        this_safe: bool,
        acc: &mut ObjAcc,
    ) {
        acc.obj.homogeneous = false;
        if !this_safe {
            acc.valid = false;
        }
        let client_ish = returns
            .iter()
            .any(|r| self.eval_ir(r).state != ClientValue::Unrelated);
        match key {
            Some(k) => {
                acc.safe_methods.remove(k);
                if client_ish {
                    acc.obj.has_any_client = true;
                    acc.obj.static_non_client.remove(k);
                    acc.obj
                        .static_props
                        .insert(k.to_owned(), ClientSlot::unproven());
                } else {
                    acc.obj.static_props.remove(k);
                    acc.obj.static_non_client.insert(k.to_owned());
                }
            }
            None => {
                acc.safe_methods.clear();
                if client_ish {
                    acc.obj.has_any_client = true;
                    acc.obj.static_non_client.clear();
                    acc.valid = false;
                } else {
                    downgrade_static_props(&mut acc.obj);
                }
            }
        }
    }
}

include!("resolve_object_data.rs");