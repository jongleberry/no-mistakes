use super::{merge_scopes, ScopeBinding};
use std::collections::BTreeMap;

pub struct LoopExits<B> {
    pub broken: Option<BTreeMap<String, B>>,
    pub continued: Option<BTreeMap<String, B>>,
}

impl<B> Default for LoopExits<B> {
    fn default() -> Self {
        Self {
            broken: None,
            continued: None,
        }
    }
}

impl<B: ScopeBinding> LoopExits<B> {
    pub fn record_break(&mut self, scope: &BTreeMap<String, B>) {
        merge_into(&mut self.broken, scope);
    }

    pub fn record_continue(&mut self, scope: &BTreeMap<String, B>) {
        merge_into(&mut self.continued, scope);
    }
}

pub fn merge_into<B: ScopeBinding>(
    slot: &mut Option<BTreeMap<String, B>>,
    scope: &BTreeMap<String, B>,
) {
    match slot {
        Some(acc) if acc != scope => {
            *acc = merge_scopes(&[std::mem::take(acc), scope.clone()]);
        }
        Some(_) => {}
        None => *slot = Some(scope.clone()),
    }
}

pub fn record_if_active<B: ScopeBinding>(
    slot: &mut Option<BTreeMap<String, B>>,
    scope: &BTreeMap<String, B>,
) {
    if let Some(acc) = slot {
        if acc != scope {
            *acc = merge_scopes(&[std::mem::take(acc), scope.clone()]);
        }
    }
}

pub fn loop_else_entry<B: ScopeBinding>(
    before: &BTreeMap<String, B>,
    body_end: &BTreeMap<String, B>,
    exits: &LoopExits<B>,
    non_empty: bool,
) -> BTreeMap<String, B> {
    let mut paths = Vec::with_capacity(3);
    if !non_empty {
        paths.push(before.clone());
    }
    paths.push(body_end.clone());
    if let Some(continued) = &exits.continued {
        paths.push(continued.clone());
    }
    merge_scopes(&paths)
}

pub fn finish_loop<B: ScopeBinding>(
    normal_end: BTreeMap<String, B>,
    body_end: BTreeMap<String, B>,
    exits: LoopExits<B>,
    has_else: bool,
) -> BTreeMap<String, B> {
    let Some(broken) = exits.broken else {
        return normal_end;
    };
    let mut paths = vec![normal_end, broken];
    if has_else {
        paths.push(body_end);
        if let Some(continued) = exits.continued {
            paths.push(continued);
        }
    }
    merge_scopes(&paths)
}
