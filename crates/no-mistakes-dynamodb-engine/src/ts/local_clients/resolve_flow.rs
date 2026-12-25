use super::flow_ir::{FlowAssignOp, FlowKey, FlowStmt};

struct FlowState {
    env: FxHashMap<FlowKey, ClientSlot>,
    reachable: bool,
    ok: bool,
    returns: Vec<ClientSlot>,
}

impl Resolver {
    fn eval_factory_flow(
        &mut self,
        stmts: &[FlowStmt],
        is_async: bool,
    ) -> Option<(Option<String>, bool)> {
        let mut state = FlowState {
            env: FxHashMap::default(),
            reachable: true,
            ok: true,
            returns: Vec::new(),
        };
        self.run_flow_stmts(stmts, &mut state);
        if !state.ok || state.reachable || state.returns.is_empty() {
            return None;
        }
        let mut wrapper_agree: Option<Option<String>> = None;
        let mut promised_agree: Option<bool> = None;
        for slot in state.returns {
            if slot.state != ClientValue::Client {
                return None;
            }
            let p = is_async || slot.promised;
            match promised_agree {
                None => promised_agree = Some(p),
                Some(prev) if prev != p => return None,
                Some(_) => {}
            }
            merge_wrapper(&mut wrapper_agree, slot.wrapper);
        }
        Some((wrapper_agree.flatten(), promised_agree.unwrap_or(is_async)))
    }

    fn run_flow_stmts(&mut self, stmts: &[FlowStmt], state: &mut FlowState) {
        for stmt in stmts {
            if !state.reachable || !state.ok {
                break;
            }
            match stmt {
                FlowStmt::VarDecl { bid, init } => {
                    let slot = self.eval_ir_env(init, &state.env);
                    state.env.insert(FlowKey::Var(*bid), slot);
                }
                FlowStmt::Assign { key, op, rhs } => {
                    let rhs_slot = self.eval_ir_env(rhs, &state.env);
                    let norm = self.normalize_flow_key(key);
                    let next = match op {
                        FlowAssignOp::Assign => rhs_slot,
                        FlowAssignOp::Coalesce => {
                            self.lookup_flow_key(&norm, &state.env).coalesce(rhs_slot)
                        }
                        FlowAssignOp::Other => ClientSlot::unproven(),
                    };
                    state.env.insert(norm, next);
                }
                FlowStmt::MapSet {
                    map,
                    key_repr,
                    value,
                } => {
                    if let Some(kr) = key_repr {
                        if self.is_stable_key_repr(kr) {
                            if let Some(ResolvedBinding::Map { wrapper, promised }) =
                                self.resolve(*map)
                            {
                                let val_slot = self.eval_ir_env(value, &state.env);
                                if val_slot.state == ClientValue::Client
                                    && val_slot.promised == promised
                                {
                                    state.env.insert(
                                        FlowKey::MapKey(*map, kr.clone()),
                                        ClientSlot::client_with(wrapper, promised),
                                    );
                                }
                            }
                        }
                    }
                }
                FlowStmt::MapInvalidate(map) => {
                    state
                        .env
                        .retain(|k, _| !matches!(k, FlowKey::MapKey(m, _) if m == map));
                }
                FlowStmt::Return(Some(ir)) => {
                    let slot = self.eval_ir_env(ir, &state.env);
                    state.returns.push(slot);
                    state.reachable = false;
                }
                FlowStmt::Return(None) => {
                    state.ok = false;
                    state.reachable = false;
                }
                FlowStmt::Throw => state.reachable = false,
                FlowStmt::Block(inner) => self.run_flow_stmts(inner, state),
                FlowStmt::If {
                    defined_when_true,
                    defined_when_false,
                    then_body,
                    else_body,
                } => {
                    let before_env = state.env.clone();
                    self.narrow_flow_keys(defined_when_true, &mut state.env);
                    self.run_flow_stmts(then_body, state);
                    let then_reachable = state.reachable;
                    let then_env = std::mem::replace(&mut state.env, before_env);
                    state.reachable = true;
                    self.narrow_flow_keys(defined_when_false, &mut state.env);
                    self.run_flow_stmts(else_body, state);
                    let else_reachable = state.reachable;
                    match (then_reachable, else_reachable) {
                        (true, true) => self.join_flow_envs(&mut state.env, &then_env),
                        (true, false) => {
                            state.env = then_env;
                            state.reachable = true;
                        }
                        (false, true) => state.reachable = true,
                        (false, false) => state.reachable = false,
                    }
                }
                FlowStmt::Other => {
                    state.ok = false;
                    state.reachable = false;
                }
            }
        }
    }
}

include!("resolve_flow_env.rs");
