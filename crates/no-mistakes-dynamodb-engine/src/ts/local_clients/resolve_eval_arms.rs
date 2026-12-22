type FlowEnv = FxHashMap<super::flow_ir::FlowKey, ClientSlot>;

impl Resolver {
    fn eval_ir_ident(&mut self, bid: u32, env: &FlowEnv) -> ClientSlot {
        if let Some(slot) = env.get(&super::flow_ir::FlowKey::Var(bid)) {
            return slot.clone();
        }
        match self.resolve(bid) {
            Some(ResolvedBinding::Client(slot)) => slot,
            _ => ClientSlot::unrelated(),
        }
    }

    fn eval_ir_call_ident(&mut self, callee: u32, optional: bool, args: &[ClientIr]) -> ClientSlot {
        match self.resolve(callee) {
            Some(ResolvedBinding::Factory { wrapper, promised }) => {
                ClientSlot::client_with(wrapper, promised).downgrade_optional(optional)
            }
            Some(ResolvedBinding::PassThroughFactory {
                param_indices,
                rest_from,
            }) => self.eval_passthrough_args(args, &param_indices, rest_from),
            Some(ResolvedBinding::UnprovenFactory) => ClientSlot::unproven(),
            _ => ClientSlot::unrelated(),
        }
    }

    fn eval_ir_cast(&mut self, inner: &ClientIr, hint: &TypeHint, env: &FlowEnv) -> ClientSlot {
        let slot = self.eval_ir_env(inner, env);
        if slot.state == ClientValue::Unrelated && self.hint_is_client(hint) {
            ClientSlot::unproven()
        } else {
            slot
        }
    }

    fn eval_ir_map_get(&mut self, map: u32, key_repr: Option<&str>, env: &FlowEnv) -> ClientSlot {
        if let Some(kr) = key_repr {
            let key = super::flow_ir::FlowKey::MapKey(map, kr.to_owned());
            if let Some(slot) = env.get(&key) {
                return slot.clone();
            }
        }
        match self.resolve(map) {
            Some(ResolvedBinding::Map { wrapper, promised }) => {
                ClientSlot::maybe_with(wrapper, promised)
            }
            Some(ResolvedBinding::UnprovenMap) => ClientSlot::unproven(),
            _ => ClientSlot::unrelated(),
        }
    }

    fn eval_ir_and(&mut self, right: &ClientIr, env: &FlowEnv) -> ClientSlot {
        if self.eval_ir_env(right, env).state != ClientValue::Unrelated {
            ClientSlot::unproven()
        } else {
            ClientSlot::unrelated()
        }
    }
}
