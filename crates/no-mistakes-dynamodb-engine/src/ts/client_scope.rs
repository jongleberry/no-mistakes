use super::command_join::join_command_scopes;
use super::const_join::join_consts;
use super::literals::StaticExpr;
use super::local_clients::ClientSlot;
use super::scope::CommandVarEntry;
use super::visit::TsCollector;
use rustc_hash::FxHashMap;

pub(super) fn join_client_scopes(
    curr: &mut [FxHashMap<String, ClientSlot>],
    other: &[FxHashMap<String, ClientSlot>],
) {
    let unrelated = ClientSlot::unrelated();
    for (scope, other_scope) in curr.iter_mut().zip(other.iter()) {
        scope.retain(|name, _| !name.starts_with('\0') || other_scope.contains_key(name));
        for (name, slot) in scope.iter_mut() {
            let rhs = other_scope.get(name).unwrap_or(&unrelated);
            *slot = slot.clone().join(rhs);
        }
    }
}

#[derive(Clone)]
pub(super) struct BranchSnapshot {
    pub(super) consts: FxHashMap<String, StaticExpr>,
    pub(super) cmds: Vec<FxHashMap<String, CommandVarEntry>>,
    pub(super) clients: Vec<FxHashMap<String, ClientSlot>>,
}

impl BranchSnapshot {
    pub(super) fn join_with(&mut self, other: BranchSnapshot) {
        join_consts(&mut self.consts, &other.consts);
        join_command_scopes(&mut self.cmds, &other.cmds);
        join_client_scopes(&mut self.clients, &other.clients);
    }
}

impl TsCollector<'_> {
    pub(super) fn snapshot_at_depth(
        &self,
        const_depth: usize,
        cmd_depth: usize,
        client_depth: usize,
    ) -> BranchSnapshot {
        let mut snap = self.snapshot_scopes();
        for shadows in self.const_shadow_scopes[const_depth..].iter().rev() {
            for (name, prev) in shadows {
                if let Some(val) = prev {
                    snap.consts.insert(name.clone(), val.clone());
                } else {
                    snap.consts.remove(name);
                }
            }
        }
        snap.cmds.truncate(cmd_depth);
        snap.clients.truncate(client_depth);
        snap
    }

    pub(super) fn snapshot_scopes(&self) -> BranchSnapshot {
        BranchSnapshot {
            consts: self.consts.clone(),
            cmds: self.command_var_scopes.clone(),
            clients: self.client_var_scopes.clone(),
        }
    }

    pub(super) fn swap_snapshot(&mut self, snap: BranchSnapshot) -> BranchSnapshot {
        BranchSnapshot {
            consts: std::mem::replace(&mut self.consts, snap.consts),
            cmds: std::mem::replace(&mut self.command_var_scopes, snap.cmds),
            clients: std::mem::replace(&mut self.client_var_scopes, snap.clients),
        }
    }

    pub(super) fn join_snapshot(&mut self, snap: BranchSnapshot) {
        join_consts(&mut self.consts, &snap.consts);
        join_command_scopes(&mut self.command_var_scopes, &snap.cmds);
        join_client_scopes(&mut self.client_var_scopes, &snap.clients);
    }

    pub(super) fn push_client_scope(&mut self) {
        self.client_var_scopes.push(FxHashMap::default());
    }

    pub(super) fn pop_client_scope(&mut self) {
        self.client_var_scopes.pop();
    }

    pub(super) fn bind_client_var(&mut self, name: String, slot: ClientSlot) {
        let scope = if self.in_var_decl {
            let idx = self.fn_scope_depths.last().map_or(0, |d| d.2);
            self.client_var_scopes.get_mut(idx)
        } else {
            self.client_var_scopes.last_mut()
        };
        if let Some(scope) = scope {
            scope.insert(name, slot);
        }
    }

    pub(super) fn assign_client_var(&mut self, name: &str, slot: ClientSlot) {
        for scope in self.client_var_scopes.iter_mut().rev() {
            if let Some(existing) = scope.get_mut(name) {
                *existing = slot;
                return;
            }
        }
        self.bind_client_var(name.to_owned(), slot);
    }

    pub(super) fn invalidate_outer_client_var(&mut self, name: &str) {
        for scope in self.client_var_scopes.iter_mut().rev() {
            if let Some(existing) = scope.get_mut(name) {
                *existing = ClientSlot::unrelated();
                break;
            }
        }
    }

    pub(super) fn lookup_client_slot(&self, name: &str) -> ClientSlot {
        for scope in self.client_var_scopes.iter().rev() {
            if let Some(slot) = scope.get(name) {
                return slot.clone();
            }
        }
        ClientSlot::unrelated()
    }

    pub(super) fn bind_synthetic_client_var(&mut self, name: String, slot: ClientSlot) {
        let idx = self.fn_scope_depths.last().map_or(0, |d| d.2);
        if let Some(scope) = self.client_var_scopes.get_mut(idx) {
            scope.insert(name, slot);
        }
    }

    pub(super) fn narrow_client_vars(&mut self, names: &[String]) {
        for name in names {
            if name.starts_with('\0') {
                if let Some((syn_key, slot)) = self.local_clients.synthetic_narrowed_slot(name) {
                    self.bind_synthetic_client_var(syn_key, slot);
                }
                continue;
            }
            for scope in self.client_var_scopes.iter_mut().rev() {
                if let Some(slot) = scope.get_mut(name) {
                    if slot
                        .binding
                        .is_none_or(|b| !self.local_clients.is_captured_mutated(b))
                    {
                        slot.narrow_defined();
                    }
                    break;
                }
            }
        }
    }
}

impl<'a> TsCollector<'a> {
    pub(super) fn walk_class_ctx(&mut self, c: &oxc_ast::ast::Class<'a>) {
        let prev = self.current_class.replace((c.span.start, false));
        oxc_ast_visit::walk::walk_class(self, c);
        self.current_class = prev;
    }

    pub(super) fn walk_method_ctx(&mut self, m: &oxc_ast::ast::MethodDefinition<'a>) {
        let prev = self.current_class;
        if let Some((span, _)) = prev {
            self.current_class = Some((span, m.r#static));
        }
        oxc_ast_visit::walk::walk_method_definition(self, m);
        self.current_class = prev;
    }

    pub(super) fn walk_prop_ctx(&mut self, p: &oxc_ast::ast::PropertyDefinition<'a>) {
        let prev = self.current_class;
        if let Some((span, _)) = prev {
            self.current_class = Some((span, p.r#static));
        }
        oxc_ast_visit::walk::walk_property_definition(self, p);
        self.current_class = prev;
    }

    pub(super) fn walk_static_block_ctx(&mut self, b: &oxc_ast::ast::StaticBlock<'a>) {
        let prev = self.current_class;
        if let Some((span, _)) = prev {
            self.current_class = Some((span, true));
        }
        oxc_ast_visit::walk::walk_static_block(self, b);
        self.current_class = prev;
    }
}
