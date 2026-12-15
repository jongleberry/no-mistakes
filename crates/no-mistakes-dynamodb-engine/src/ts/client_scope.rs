use super::literals::{ObjectEntry, StaticExpr};
use super::scope::CommandVarEntry;
use super::visit::TsCollector;
use crate::facts::DynamoOpKind;
use rustc_hash::FxHashMap;

const SHARED_SCALAR_FIELDS: &[&str] = &[
    "TableName",
    "IndexName",
    "ConsistentRead",
    "KeyConditionExpression",
    "FilterExpression",
    "ExpressionAttributeNames",
    "Limit",
];

fn effective_prop<'b>(expr: &'b StaticExpr, key: &str) -> Option<&'b StaticExpr> {
    let StaticExpr::Object { entries, .. } = expr else {
        return None;
    };
    for entry in entries.iter().rev() {
        match entry {
            ObjectEntry::DynamicSpread => return None,
            ObjectEntry::Prop(k, val) if k == key => return Some(val),
            ObjectEntry::Prop(_, _) => {}
        }
    }
    None
}

fn merge_command_input(a: Option<&StaticExpr>, b: Option<&StaticExpr>) -> Option<StaticExpr> {
    let mut entries = vec![ObjectEntry::DynamicSpread];
    if let (Some(oa), Some(ob)) = (a, b) {
        for &key in SHARED_SCALAR_FIELDS {
            if let (Some(va), Some(vb)) = (effective_prop(oa, key), effective_prop(ob, key)) {
                if va == vb && !matches!(va, StaticExpr::Dynamic) {
                    entries.push(ObjectEntry::Prop(key.to_owned(), va.clone()));
                }
            }
        }
    }
    Some(StaticExpr::Object {
        entries,
        has_spread: true,
        pk_literal: None,
    })
}

pub(super) fn join_command_scopes(
    curr: &mut [FxHashMap<String, Option<CommandVarEntry>>],
    other: &[FxHashMap<String, Option<CommandVarEntry>>],
) {
    for (scope, other_scope) in curr.iter_mut().zip(other.iter()) {
        for (name, slot) in scope.iter_mut() {
            match (&*slot, other_scope.get(name).and_then(|o| o.as_ref())) {
                (Some(a), Some(b)) if a == b => {}
                (Some((op_a, in_a)), Some((op_b, in_b))) if op_a == op_b => {
                    *slot = Some((*op_a, merge_command_input(in_a.as_ref(), in_b.as_ref())));
                }
                (Some((DynamoOpKind::Scan, _)), _) => {}
                (_, Some((DynamoOpKind::Scan, in_b))) => {
                    *slot = Some((DynamoOpKind::Scan, in_b.clone()));
                }
                _ => *slot = None,
            }
        }
    }
}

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

pub(super) struct BranchSnapshot {
    consts: FxHashMap<String, StaticExpr>,
    cmds: Vec<FxHashMap<String, Option<CommandVarEntry>>>,
    clients: Vec<FxHashMap<String, bool>>,
}

impl<'a> TsCollector<'a> {
    pub(super) fn snapshot_for_iife_return(&self, base_const_depth: usize) -> BranchSnapshot {
        let mut snap = self.snapshot_scopes();
        for shadows in self.const_shadow_scopes[base_const_depth..].iter().rev() {
            for (name, prev) in shadows {
                if let Some(val) = prev {
                    snap.consts.insert(name.clone(), val.clone());
                } else {
                    snap.consts.remove(name);
                }
            }
        }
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
        if let Some(scope) = self.client_var_scopes.last_mut() {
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
