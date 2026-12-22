fn clone_init_props(props: &[ObjInitProp]) -> Vec<ObjInitProp> {
    props
        .iter()
        .map(|p| match p {
            ObjInitProp::Spread(ir) => ObjInitProp::Spread(ir.clone()),
            ObjInitProp::Method { key, this_safe } => ObjInitProp::Method {
                key: key.clone(),
                this_safe: *this_safe,
            },
            ObjInitProp::Getter {
                key,
                returns,
                this_safe,
            } => ObjInitProp::Getter {
                key: key.clone(),
                returns: returns.clone(),
                this_safe: *this_safe,
            },
            ObjInitProp::Setter { this_safe } => ObjInitProp::Setter {
                this_safe: *this_safe,
            },
            ObjInitProp::Data {
                key,
                value,
                this_safe_method,
            } => ObjInitProp::Data {
                key: key.clone(),
                value: value.clone(),
                this_safe_method: *this_safe_method,
            },
        })
        .collect()
}

fn clone_writes(writes: &[ObjectWrite]) -> Vec<ObjectWrite> {
    writes
        .iter()
        .map(|w| ObjectWrite {
            prop: w.prop.clone(),
            value: w.value.clone(),
            op: w.op,
        })
        .collect()
}

fn combine_object_slot(existing: &ClientSlot, incoming: &ClientSlot, op: ObjectWriteOp) -> ClientSlot {
    if op == ObjectWriteOp::Coalesce {
        let after = existing.clone().coalesce(incoming.clone());
        existing.clone().join(&after)
    } else {
        existing.clone().join(incoming)
    }
}

fn downgrade_static_props(obj: &mut ResolvedObject) {
    for v in obj.static_props.values_mut() {
        *v = ClientSlot::unproven();
    }
}

impl Resolver {
    fn apply_obj_data(
        &mut self,
        key: Option<&str>,
        value: &ClientIr,
        this_safe_method: bool,
        acc: &mut ObjAcc,
    ) {
        let slot = self.eval_ir(value);
        let client_ish = slot.state != ClientValue::Unrelated;
        let Some(k) = key else {
            acc.obj.homogeneous = false;
            acc.safe_methods.clear();
            if client_ish {
                acc.obj.has_any_client = true;
                acc.obj.static_non_client.clear();
                if slot.state == ClientValue::Client {
                    merge_wrapper(&mut acc.wrapper_agree, slot.wrapper.clone());
                    for v in acc.obj.static_props.values_mut() {
                        *v = v.clone().join(&slot);
                    }
                } else {
                    acc.valid = false;
                }
            } else {
                downgrade_static_props(&mut acc.obj);
            }
            return;
        };
        if this_safe_method {
            acc.safe_methods.insert(k.to_owned());
        } else {
            acc.safe_methods.remove(k);
        }
        if slot.state == ClientValue::Client {
            acc.obj.has_any_client = true;
            merge_wrapper(&mut acc.wrapper_agree, slot.wrapper.clone());
            acc.obj.static_non_client.remove(k);
            acc.obj.static_props.insert(k.to_owned(), slot);
        } else {
            acc.obj.homogeneous = false;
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
    }

    fn apply_object_writes(&mut self, writes: &[ObjectWrite], acc: &mut ObjAcc) {
        for write in writes {
            match &write.prop {
                Some(k) => {
                    acc.safe_methods.remove(k);
                }
                None => acc.safe_methods.clear(),
            }
            if write.op == ObjectWriteOp::Unsafe {
                acc.obj.homogeneous = false;
                match &write.prop {
                    Some(k) if acc.obj.static_props.contains_key(k) => {
                        acc.obj
                            .static_props
                            .insert(k.clone(), ClientSlot::unproven());
                        acc.obj.has_any_client = true;
                    }
                    None => acc.valid = false,
                    _ => {}
                }
                continue;
            }
            let Some(val) = &write.value else {
                acc.valid = false;
                continue;
            };
            let slot = self.eval_ir(val);
            let client_ish = slot.state != ClientValue::Unrelated;
            if let Some(k) = &write.prop {
                if slot.state == ClientValue::Client {
                    acc.obj.has_any_client = true;
                    if acc.obj.static_non_client.remove(k) {
                        acc.obj.homogeneous = false;
                        acc.obj
                            .static_props
                            .insert(k.clone(), ClientSlot::unproven());
                    } else if let Some(existing) = acc.obj.static_props.get_mut(k) {
                        *existing = combine_object_slot(existing, &slot, write.op);
                        merge_wrapper(&mut acc.wrapper_agree, existing.wrapper.clone());
                    } else {
                        merge_wrapper(&mut acc.wrapper_agree, slot.wrapper.clone());
                        acc.obj
                            .static_props
                            .insert(k.clone(), ClientSlot::maybe_with_wrapper(slot.wrapper));
                    }
                } else {
                    acc.obj.homogeneous = false;
                    if acc.obj.static_props.contains_key(k) || client_ish {
                        acc.obj.has_any_client = true;
                        acc.obj.static_non_client.remove(k);
                        acc.obj
                            .static_props
                            .insert(k.clone(), ClientSlot::unproven());
                    }
                }
            } else if slot.state == ClientValue::Client {
                acc.obj.has_dynamic_writes = true;
                acc.obj.has_any_client = true;
                acc.obj.static_non_client.clear();
                merge_wrapper(&mut acc.wrapper_agree, slot.wrapper.clone());
                for v in acc.obj.static_props.values_mut() {
                    *v = combine_object_slot(v, &slot, write.op);
                }
            } else {
                if client_ish {
                    acc.obj.has_any_client = true;
                }
                acc.valid = false;
            }
        }
    }
}