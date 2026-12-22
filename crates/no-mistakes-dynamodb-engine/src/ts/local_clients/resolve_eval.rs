impl Resolver {
    fn eval_ir(&mut self, ir: &ClientIr) -> ClientSlot {
        let empty = FxHashMap::default();
        self.eval_ir_env(ir, &empty)
    }

    fn eval_ir_env(
        &mut self,
        ir: &ClientIr,
        env: &FxHashMap<super::flow_ir::FlowKey, ClientSlot>,
    ) -> ClientSlot {
        use super::flow_ir::FlowKey;
        match ir {
            ClientIr::SdkClient => ClientSlot::sdk_client(),
            ClientIr::MaybeSdkClient => ClientSlot::maybe_with_wrapper(None),
            ClientIr::Wrapper(name) => ClientSlot::wrapper(name.clone()),
            ClientIr::Ident(bid) => {
                if let Some(slot) = env.get(&FlowKey::Var(*bid)) {
                    return slot.clone();
                }
                match self.resolve(*bid) {
                    Some(ResolvedBinding::Client(slot)) => slot,
                    _ => ClientSlot::unrelated(),
                }
            }
            ClientIr::ThisClass { .. } => ClientSlot::unrelated(),
            ClientIr::NonNull(inner) => self.eval_ir_env(inner, env).non_null(),
            ClientIr::Await(inner) => self.eval_ir_env(inner, env).awaited(),
            ClientIr::PromiseResolve(inner) => self.eval_ir_env(inner, env).promise_of(),
            ClientIr::CallIdent {
                callee,
                optional,
                args,
            } => match self.resolve(*callee) {
                Some(ResolvedBinding::Factory { wrapper, promised }) => {
                    ClientSlot::client_with(wrapper, promised).downgrade_optional(*optional)
                }
                Some(ResolvedBinding::PassThroughFactory {
                    param_indices,
                    rest_from,
                }) => self.eval_passthrough_args(args, &param_indices, rest_from),
                Some(ResolvedBinding::UnprovenFactory) => ClientSlot::unproven(),
                _ => ClientSlot::unrelated(),
            },
            ClientIr::MethodCall {
                obj,
                name,
                optional,
            } => self.eval_ir_method_call(obj, name, *optional),
            ClientIr::Spread(inner) => self.eval_ir_env(inner, env),
            ClientIr::CastClient(inner, hint) => {
                let slot = self.eval_ir_env(inner, env);
                if slot.state == ClientValue::Unrelated && self.hint_is_client(hint) {
                    ClientSlot::unproven()
                } else {
                    slot
                }
            }
            ClientIr::MapGet { map, key_repr } => {
                if let Some(kr) = key_repr {
                    if let Some(slot) = env.get(&FlowKey::MapKey(*map, kr.clone())) {
                        return slot.clone();
                    }
                }
                match self.resolve(*map) {
                    Some(ResolvedBinding::Map { wrapper, promised }) => {
                        ClientSlot::maybe_with(wrapper, promised)
                    }
                    Some(ResolvedBinding::UnprovenMap) => ClientSlot::unproven(),
                    _ => ClientSlot::unrelated(),
                }
            }
            ClientIr::Member {
                obj,
                key,
                key_repr,
                optional,
            } => self.eval_ir_member(obj, key.as_deref(), key_repr.as_deref(), *optional, env),
            ClientIr::PrivateField {
                obj,
                name,
                optional,
            } => self.eval_ir_private_field(obj, name, *optional, env),
            ClientIr::InlineObj(_) | ClientIr::Absence | ClientIr::Other => ClientSlot::unrelated(),
            ClientIr::Coalesce(l, r) => self.eval_ir_env(l, env).coalesce(self.eval_ir_env(r, env)),
            ClientIr::Cond(c, a) => self.eval_ir_env(c, env).join(&self.eval_ir_env(a, env)),
            ClientIr::And(r) => {
                if self.eval_ir_env(r, env).state != ClientValue::Unrelated {
                    ClientSlot::unproven()
                } else {
                    ClientSlot::unrelated()
                }
            }
        }
    }

    fn eval_ir_member(
        &mut self,
        obj: &ClientIr,
        key: Option<&str>,
        key_repr: Option<&str>,
        optional: bool,
        env: &FxHashMap<super::flow_ir::FlowKey, ClientSlot>,
    ) -> ClientSlot {
        use super::flow_ir::FlowKey;
        match obj {
            ClientIr::ThisClass {
                class_span,
                is_static,
            } => {
                let Some(name) = key else {
                    return ClientSlot::unrelated();
                };
                let fk = FlowKey::ClassField {
                    class_span: *class_span,
                    is_static: *is_static,
                    name: name.to_owned(),
                };
                if let Some(slot) = env.get(&fk) {
                    return slot.clone().downgrade_optional(optional);
                }
                self.resolve_class_field(*class_span, *is_static, name)
                    .downgrade_optional(optional)
            }
            ClientIr::Ident(bid) => {
                if let Some(kr) = key_repr {
                    if let Some(slot) = env.get(&FlowKey::ObjKey(*bid, kr.to_owned())) {
                        return slot.clone().downgrade_optional(optional);
                    }
                }
                match self.resolve(*bid) {
                    Some(ResolvedBinding::Object(resolved)) => {
                        eval_object_slot(&resolved, key, optional)
                    }
                    Some(ResolvedBinding::UnprovenObject) => ClientSlot::unproven(),
                    Some(ResolvedBinding::Class(class_span)) => {
                        let Some(name) = key else {
                            return ClientSlot::unrelated();
                        };
                        let fk = FlowKey::ClassField {
                            class_span,
                            is_static: true,
                            name: name.to_owned(),
                        };
                        if let Some(slot) = env.get(&fk) {
                            return slot.clone().downgrade_optional(optional);
                        }
                        self.resolve_class_field(class_span, true, name)
                            .downgrade_optional(optional)
                    }
                    _ => ClientSlot::unrelated(),
                }
            }
            ClientIr::InlineObj(entries) => self.eval_inline_entries(entries, key, optional),
            _ => ClientSlot::unrelated(),
        }
    }
}

include!("resolve_eval_inline.rs");
