fn merge_promised(acc: &mut Option<bool>, next: bool, homogeneous: &mut bool) {
    match acc {
        None => *acc = Some(next),
        Some(prev) if *prev != next => *homogeneous = false,
        Some(_) => {}
    }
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
                acc.static_absent.clear();
                if slot.state == ClientValue::Client {
                    merge_wrapper(&mut acc.wrapper_agree, slot.wrapper.clone());
                    merge_promised(&mut acc.promised_agree, slot.promised, &mut acc.obj.homogeneous);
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
            merge_promised(&mut acc.promised_agree, slot.promised, &mut acc.obj.homogeneous);
            acc.obj.static_non_client.remove(k);
            acc.static_absent.remove(k);
            acc.obj.static_props.insert(k.to_owned(), slot);
        } else {
            acc.obj.homogeneous = false;
            if client_ish {
                acc.obj.has_any_client = true;
                acc.obj.static_non_client.remove(k);
                acc.static_absent.remove(k);
                acc.obj
                    .static_props
                    .insert(k.to_owned(), ClientSlot::unproven());
            } else {
                acc.obj.static_props.remove(k);
                if matches!(value, ClientIr::Absence) {
                    acc.obj.static_non_client.remove(k);
                    acc.static_absent.insert(k.to_owned());
                } else {
                    acc.static_absent.remove(k);
                    acc.obj.static_non_client.insert(k.to_owned());
                }
            }
        }
    }

    fn apply_static_object_write(
        &self,
        k: &str,
        val: &ClientIr,
        slot: ClientSlot,
        op: ObjectWriteOp,
        acc: &mut ObjAcc,
    ) {
        if slot.state == ClientValue::Client {
            acc.obj.has_any_client = true;
            if acc.obj.static_non_client.remove(k) {
                acc.obj.homogeneous = false;
                acc.obj
                    .static_props
                    .insert(k.to_owned(), ClientSlot::unproven());
            } else if let Some(existing) = acc.obj.static_props.get_mut(k) {
                *existing = combine_object_slot(existing, &slot, op);
                merge_wrapper(&mut acc.wrapper_agree, existing.wrapper.clone());
            } else {
                acc.static_absent.remove(k);
                merge_wrapper(&mut acc.wrapper_agree, slot.wrapper.clone());
                merge_promised(&mut acc.promised_agree, slot.promised, &mut acc.obj.homogeneous);
                acc.obj
                    .static_props
                    .insert(k.to_owned(), ClientSlot::maybe_with(slot.wrapper, slot.promised));
            }
            return;
        }
        acc.obj.homogeneous = false;
        if acc.obj.static_props.contains_key(k) || slot.state != ClientValue::Unrelated {
            acc.obj.has_any_client = true;
            acc.static_absent.remove(k);
            acc.obj.static_non_client.remove(k);
            acc.obj
                .static_props
                .insert(k.to_owned(), ClientSlot::unproven());
        } else if !matches!(val, ClientIr::Absence) {
            acc.static_absent.remove(k);
            acc.obj.static_non_client.insert(k.to_owned());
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
            let Some(val) = self.effective_write_ir(write.value.as_ref(), write.reaching.as_ref())
            else {
                acc.valid = false;
                continue;
            };
            let val = val.clone();
            let slot = self.eval_ir(&val);
            if let Some(k) = &write.prop {
                self.apply_static_object_write(k, &val, slot, write.op, acc);
            } else if slot.state == ClientValue::Client {
                acc.obj.has_dynamic_writes = true;
                acc.obj.has_any_client = true;
                acc.obj.static_non_client.clear();
                acc.static_absent.clear();
                merge_wrapper(&mut acc.wrapper_agree, slot.wrapper.clone());
                merge_promised(&mut acc.promised_agree, slot.promised, &mut acc.obj.homogeneous);
                for v in acc.obj.static_props.values_mut() {
                    *v = combine_object_slot(v, &slot, write.op);
                }
            } else {
                if slot.state != ClientValue::Unrelated {
                    acc.obj.has_any_client = true;
                }
                acc.valid = false;
            }
        }
    }
}