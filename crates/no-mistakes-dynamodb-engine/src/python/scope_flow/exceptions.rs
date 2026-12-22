use super::{merge_into, merge_scopes, record_if_active, LoopExits, ScopeBinding};
use ruff_python_ast::{ExceptHandler, Stmt, StmtTry};
use std::collections::BTreeMap;

type Scope<B> = BTreeMap<String, B>;

pub struct Exceptions<B> {
    pub(super) handlers: Option<Scope<B>>,
    pub(super) cleanup: Option<Scope<B>>,
    pub(super) in_with: bool,
    pub(super) raised: Option<Scope<B>>,
}

impl<B> Default for Exceptions<B> {
    fn default() -> Self {
        Self {
            handlers: None,
            cleanup: None,
            in_with: false,
            raised: None,
        }
    }
}

impl<B: ScopeBinding> Exceptions<B> {
    pub fn finish_stmt(
        &mut self,
        stmt: &Stmt,
        scope: &Scope<B>,
        exits: Option<&mut LoopExits<B>>,
    ) -> bool {
        record_if_active(&mut self.handlers, scope);
        self.record_bound(scope);
        match (stmt, exits) {
            (Stmt::Break(_), Some(loop_exits)) => loop_exits.record_break(scope),
            (Stmt::Continue(_), Some(loop_exits)) => loop_exits.record_continue(scope),
            (Stmt::Raise(_), _) if self.in_with => merge_into(&mut self.raised, scope),
            _ => {}
        }
        !matches!(
            stmt,
            Stmt::Return(_) | Stmt::Raise(_) | Stmt::Break(_) | Stmt::Continue(_)
        )
    }

    // An unbound name raises before its method can run. A bound local, even
    // one with no SDK or task origin, competes with every other bound value.
    pub(super) fn record_bound(&mut self, scope: &Scope<B>) {
        let Some(cleanup) = &mut self.cleanup else {
            return;
        };
        for (name, binding) in scope {
            if let Some(old) = cleanup.get_mut(name) {
                if old != binding {
                    *old = old.merge_definite(binding).unwrap_or_else(|| {
                        old.to_uncertain().combine_uncertain(binding.to_uncertain())
                    });
                }
            } else {
                cleanup.insert(name.clone(), binding.clone());
            }
        }
    }
}

pub(super) fn visit_try<B: ScopeBinding, T: Copy>(
    walker: &mut (impl super::Flow<B, T> + ?Sized),
    node: &StmtTry,
    scope: &mut Scope<B>,
    ctx: T,
) -> bool {
    let outer = std::mem::take(walker.exceptions());
    let frame = walker.exceptions();
    frame.in_with = outer.in_with;
    frame.handlers = Some(scope.clone());
    if !node.finalbody.is_empty() || outer.cleanup.is_some() {
        frame.cleanup = Some(scope.clone());
    }
    let pending = walker.loops().take();
    *walker.loops() = pending.as_ref().map(|_| LoopExits::default());
    let live = walker.block(&node.body, scope, ctx);
    let entry = walker.exceptions().handlers.clone().unwrap_or_default();
    if node
        .handlers
        .iter()
        .any(|ExceptHandler::ExceptHandler(h)| h.type_.is_none())
    {
        walker.exceptions().raised = None;
    }
    let mut paths = Vec::new();
    if live && walker.block(&node.orelse, scope, ctx) {
        paths.push(scope.clone());
    }
    for handler in &node.handlers {
        let ExceptHandler::ExceptHandler(h) = handler;
        let mut inner = entry.clone();
        if let Some(ty) = &h.type_ {
            walker.test(ty, &mut inner, ctx);
        }
        if let Some(name) = &h.name {
            inner.remove(name.as_str());
        }
        if walker.block(&h.body, &mut inner, ctx) {
            if let Some(name) = &h.name {
                inner.remove(name.as_str());
            }
            paths.push(inner);
        }
    }
    let frame = std::mem::replace(walker.exceptions(), outer);
    if let Some(entry) = frame.handlers {
        record_if_active(&mut walker.exceptions().handlers, &entry);
    }
    if let Some(all) = &frame.cleanup {
        walker.exceptions().record_bound(all);
    }
    let mut raised = frame.raised;
    let mut exits = std::mem::replace(walker.loops(), pending).unwrap_or_default();
    let mut normal = (!paths.is_empty()).then(|| merge_scopes(&paths));
    if let Some(mut all) = frame.cleanup.filter(|_| !node.finalbody.is_empty()) {
        // Inspect calls once with exceptional and returning paths included.
        // Transfer final assignments separately to each continuing destination.
        if !walker.block(&node.finalbody, &mut all, ctx) {
            return false;
        }
        let prev = std::mem::replace(walker.collecting(), true);
        let saved = walker.loops().take();
        for path in [
            &mut normal,
            &mut exits.broken,
            &mut exits.continued,
            &mut raised,
        ]
        .into_iter()
        .flatten()
        {
            walker.block(&node.finalbody, path, ctx);
        }
        *walker.loops() = saved;
        *walker.collecting() = prev;
    }
    if let Some(path) = raised {
        merge_into(&mut walker.exceptions().raised, &path);
    }
    if let Some(parent) = walker.loops() {
        if let Some(path) = exits.broken {
            parent.record_break(&path);
        }
        if let Some(path) = exits.continued {
            parent.record_continue(&path);
        }
    }
    if let Some(path) = normal {
        *scope = path;
        true
    } else {
        false
    }
}
