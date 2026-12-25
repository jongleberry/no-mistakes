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
        match ir {
            ClientIr::SdkClient => ClientSlot::sdk_client(),
            ClientIr::MaybeSdkClient => ClientSlot::maybe_with_wrapper(None),
            ClientIr::Wrapper(name) => ClientSlot::wrapper(name.clone()),
            ClientIr::Ident(bid) => self.eval_ir_ident(*bid, env),
            ClientIr::NonNull(inner) => self.eval_ir_env(inner, env).non_null(),
            ClientIr::Await(inner) => self.eval_ir_env(inner, env).awaited(),
            ClientIr::PromiseResolve(inner) => self.eval_ir_env(inner, env).promise_of(),
            ClientIr::CallIdent {
                callee,
                optional,
                args,
            } => self.eval_ir_call_ident(*callee, *optional, args),
            ClientIr::MethodCall {
                obj,
                name,
                optional,
            } => self.eval_ir_method_call(obj, name, *optional),
            ClientIr::CastClient(inner, hint) => self.eval_ir_cast(inner, hint, env),
            ClientIr::MapGet { map, key_repr } => {
                self.eval_ir_map_get(*map, key_repr.as_deref(), env)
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
            // A bare `this` or a spread argument is not itself a client.
            ClientIr::ThisClass { .. }
            | ClientIr::Spread(_)
            | ClientIr::InlineObj(_)
            | ClientIr::Absence
            | ClientIr::Other => ClientSlot::unrelated(),
            ClientIr::Coalesce(l, r) => self.eval_ir_env(l, env).coalesce(self.eval_ir_env(r, env)),
            ClientIr::Cond(c, a) => self.eval_ir_env(c, env).join(&self.eval_ir_env(a, env)),
            ClientIr::And(r) => self.eval_ir_and(r, env),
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
include!("resolve_eval_arms.rs");
