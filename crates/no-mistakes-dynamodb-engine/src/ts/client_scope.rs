use super::command_join::join_command_scopes;
use super::literals::StaticExpr;
use super::scope::CommandVarEntry;
use super::visit::TsCollector;
use rustc_hash::FxHashMap;

pub(super) fn join_client_scopes(
    curr: &mut [FxHashMap<String, bool>],
    other: &[FxHashMap<String, bool>],
) {
    for (scope, other_scope) in curr.iter_mut().zip(other.iter()) {
        for (name, slot) in scope.iter_mut() {
            *slot &= other_scope.get(name).copied().unwrap_or(false);
        }
    }
}

#[derive(Clone)]
pub(super) struct BranchSnapshot {
    pub(super) consts: FxHashMap<String, StaticExpr>,
    pub(super) cmds: Vec<FxHashMap<String, CommandVarEntry>>,
    pub(super) clients: Vec<FxHashMap<String, bool>>,
}

impl BranchSnapshot {
    pub(super) fn join_with(&mut self, other: BranchSnapshot) {
        self.consts.retain(|k, v| other.consts.get(k) == Some(v));
        join_command_scopes(&mut self.cmds, &other.cmds);
        join_client_scopes(&mut self.clients, &other.clients);
    }
}

impl<'a> TsCollector<'a> {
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
        self.consts.retain(|k, v| snap.consts.get(k) == Some(v));
        join_command_scopes(&mut self.command_var_scopes, &snap.cmds);
        join_client_scopes(&mut self.client_var_scopes, &snap.clients);
    }

    pub(super) fn push_client_scope(&mut self) {
        self.client_var_scopes.push(FxHashMap::default());
    }

    pub(super) fn pop_client_scope(&mut self) {
        self.client_var_scopes.pop();
    }

    pub(super) fn bind_client_var(&mut self, name: String, is_client: bool) {
        let scope = if self.in_var_decl {
            let idx = self.fn_scope_depths.last().map_or(0, |d| d.2);
            self.client_var_scopes.get_mut(idx)
        } else {
            self.client_var_scopes.last_mut()
        };
        if let Some(scope) = scope {
            scope.insert(name, is_client);
        }
    }

    pub(super) fn assign_client_var(&mut self, name: &str, is_client: bool) {
        for scope in self.client_var_scopes.iter_mut().rev() {
            if let Some(slot) = scope.get_mut(name) {
                *slot = is_client;
                return;
            }
        }
        self.bind_client_var(name.to_owned(), is_client);
    }

    pub(super) fn invalidate_outer_client_var(&mut self, name: &str) {
        for scope in self.client_var_scopes.iter_mut().rev() {
            if let Some(slot) = scope.get_mut(name) {
                *slot = false;
                break;
            }
        }
    }

    pub(super) fn lookup_client_var(&self, name: &str) -> bool {
        for scope in self.client_var_scopes.iter().rev() {
            if let Some(&is_client) = scope.get(name) {
                return is_client;
            }
        }
        false
    }
}
