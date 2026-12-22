use super::super::extract_held_client::HeldClientCheckout;
use super::super::extract_held_client_flow::Flow;
use super::super::extract_held_client_flow_exits::{Exit, Exits};
use super::{emit, extend, Hold};
use crate::extract::CallableId;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, Statement};
use oxc_span::GetSpan;
use std::sync::Arc;

#[path = "extract_held_client_factory_end.rs"]
mod end;
use end::{awaited_call_span, factory_end_expr, ReleaseKind};

#[cfg(test)]
#[path = "extract_held_client_factory_tests.rs"]
mod tests;

fn hold_matches_end(hold: &Hold, name: &str, kind: ReleaseKind<'_>) -> bool {
    hold.names.iter().any(|alias| alias == name)
        && match kind {
            ReleaseKind::SyncDispose | ReleaseKind::AsyncDispose => {
                hold.factory_end_methods.is_some()
            }
            ReleaseKind::AwaitedMethod(method) => hold
                .factory_end_methods
                .as_deref()
                .is_some_and(|methods| methods.iter().any(|m| m == method)),
        }
}

fn close_matching(
    active: &mut Vec<Hold>,
    name: &str,
    kind: ReleaseKind<'_>,
    at: u32,
    owner: Option<CallableId>,
    out: &mut Vec<HeldClientCheckout>,
) {
    let mut kept = Vec::new();
    for mut hold in active.drain(..) {
        if hold_matches_end(&hold, name, kind) {
            hold.end = at;
            emit(&hold, owner, out);
        } else {
            kept.push(hold);
        }
    }
    *active = kept;
}

impl Hold {
    pub(in crate::extract) fn pool(name: &str, call_start: u32, call_end: u32, end: u32) -> Self {
        Self {
            names: vec![name.to_owned()],
            hidden: Vec::new(),
            conditional: Vec::new(),
            connect_call_start: call_start,
            connect_call_end: call_end,
            start: call_end,
            end,
            factory_end_methods: None,
            scoped_id: None,
        }
    }
}

pub(in crate::extract) fn close_scoped_holds(
    active: &mut Vec<Hold>,
    paths: &mut Exits,
    scope_id: u32,
) {
    active.retain(|hold| hold.scoped_id != Some(scope_id));
    for (_, holds) in &mut paths.0 {
        holds.retain(|hold| hold.scoped_id != Some(scope_id));
    }
}

pub(in crate::extract) fn same_hold(left: &Hold, right: &Hold) -> bool {
    left.connect_call_start == right.connect_call_start
        && left.factory_end_methods == right.factory_end_methods
}

impl Flow<'_> {
    pub(in crate::extract) fn apply_factory_end_expr(
        &mut self,
        active: &mut Vec<Hold>,
        expr: &Expression<'_>,
    ) -> bool {
        let Some((name, kind, call)) = factory_end_expr(expr, self.factory_end_groups) else {
            return false;
        };
        if !active.iter().any(|h| hold_matches_end(h, name, kind)) {
            return false;
        }
        close_matching(active, name, kind, call.span.end - 1, self.owner, self.out);
        true
    }

    pub(in crate::extract) fn push_factory_holds(
        &mut self,
        active: &mut Vec<Hold>,
        name: &str,
        init: &Expression<'_>,
        start: u32,
        scoped: bool,
    ) {
        let Some((call_start, call_end)) = (!self.factory_end_groups.is_empty())
            .then(|| awaited_call_span(init))
            .flatten()
        else {
            return;
        };
        let scoped_id = scoped.then_some(self.scope_ids.0);
        for group in self.factory_end_groups {
            active.push(Hold {
                names: vec![name.to_owned()],
                hidden: Vec::new(),
                conditional: Vec::new(),
                connect_call_start: call_start,
                connect_call_end: call_end,
                start: call_end,
                end: start,
                factory_end_methods: Some(Arc::clone(group)),
                scoped_id,
            });
        }
    }

    pub(in crate::extract) fn try_factory_end(
        &mut self,
        stmt: &Statement<'_>,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
    ) -> bool {
        let Statement::ExpressionStatement(expr_stmt) = stmt else {
            return false;
        };
        let expr = match unwrap_ts_wrappers(&expr_stmt.expression) {
            Expression::YieldExpression(y) => match y.argument.as_ref() {
                Some(arg) => arg,
                None => return false,
            },
            other => other,
        };
        let Some((name, kind, call)) = factory_end_expr(expr, self.factory_end_groups) else {
            return false;
        };
        if !active.iter().any(|h| hold_matches_end(h, name, kind)) {
            return false;
        }
        let at = if self.release_arguments(active, name, call, exits) {
            extend(active, stmt.span().end);
            call.span.end - 1
        } else {
            stmt.span().start
        };
        close_matching(active, name, kind, at, self.owner, self.out);
        extend(active, stmt.span().end);
        if self.track_throws && !active.is_empty() {
            exits.add(Exit::Throw, active, call.span.end);
        }
        true
    }
}
