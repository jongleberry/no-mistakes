use super::extract_held_client::HeldClientCheckout;
use super::extract_held_client_flow::{cover_statements, is_abrupt};
use super::extract_held_client_hold::{clone_at, extend, flush, reset_at, union_holds, Hold};
use super::extract_held_client_release::statement_releases;
use crate::extract::CallableId;
use crate::fx::FxHashSet;
use oxc_ast::ast::{Statement, SwitchCase, SwitchStatement};
use oxc_span::GetSpan;

pub(super) fn cover_control(
    stmt: &Statement<'_>,
    active: &mut Vec<Hold>,
    owner: Option<CallableId>,
    out: &mut Vec<HeldClientCheckout>,
    seen: &mut FxHashSet<usize>,
) {
    extend(active, stmt.span().start);
    flush(active, owner, out);
    match stmt {
        Statement::BlockStatement(block) => {
            cover_statements(&block.body, owner, active, out, seen);
        }
        Statement::IfStatement(if_stmt) => {
            let mut then_holds = clone_at(active, if_stmt.consequent.span().start);
            cover_one(&if_stmt.consequent, owner, &mut then_holds, out, seen);
            let else_holds = if let Some(alt) = &if_stmt.alternate {
                let mut holds = clone_at(active, alt.span().start);
                cover_one(alt, owner, &mut holds, out, seen);
                holds
            } else {
                clone_at(active, if_stmt.span.end)
            };
            *active = union_holds(then_holds, else_holds, if_stmt.span.end);
        }
        Statement::TryStatement(try_stmt) => cover_try(try_stmt, active, owner, out, seen),
        Statement::SwitchStatement(switch_stmt) => {
            cover_switch(switch_stmt, active, owner, out, seen);
        }
        Statement::LabeledStatement(labeled) => {
            cover_one(&labeled.body, owner, active, out, seen);
        }
        Statement::WhileStatement(_)
        | Statement::DoWhileStatement(_)
        | Statement::ForStatement(_)
        | Statement::ForInStatement(_)
        | Statement::ForOfStatement(_) => cover_loop(stmt, active, owner, out, seen),
        _ => {}
    }
    if !matches!(
        stmt,
        Statement::BlockStatement(_) | Statement::LabeledStatement(_)
    ) {
        *active = reset_at(std::mem::take(active), stmt.span().end);
    }
}

fn cover_try(
    try_stmt: &oxc_ast::ast::TryStatement<'_>,
    active: &mut Vec<Hold>,
    owner: Option<CallableId>,
    out: &mut Vec<HeldClientCheckout>,
    seen: &mut FxHashSet<usize>,
) {
    let entry = clone_at(active, try_stmt.block.span.start);
    let mut try_holds = entry.clone();
    cover_statements(&try_stmt.block.body, owner, &mut try_holds, out, seen);
    if let Some(handler) = &try_stmt.handler {
        let mut catch_holds: Vec<Hold> = entry
            .iter()
            .filter(|hold| {
                !try_stmt
                    .block
                    .body
                    .iter()
                    .any(|stmt| statement_releases(stmt, &hold.name))
            })
            .cloned()
            .map(|mut hold| {
                hold.start = handler.body.span.start;
                hold.end = handler.body.span.start;
                hold
            })
            .collect();
        cover_statements(&handler.body.body, owner, &mut catch_holds, out, seen);
        try_holds = union_holds(try_holds, catch_holds, handler.body.span.end);
    }
    if let Some(finalizer) = &try_stmt.finalizer {
        let mut fin = clone_at(&try_holds, finalizer.span.start);
        cover_statements(&finalizer.body, owner, &mut fin, out, seen);
        try_holds = fin;
    }
    *active = reset_at(try_holds, try_stmt.span.end);
}

fn cover_loop(
    stmt: &Statement<'_>,
    active: &mut Vec<Hold>,
    owner: Option<CallableId>,
    out: &mut Vec<HeldClientCheckout>,
    seen: &mut FxHashSet<usize>,
) {
    let (body, always_enters) = match stmt {
        Statement::WhileStatement(loop_stmt) => (&loop_stmt.body, false),
        Statement::DoWhileStatement(loop_stmt) => (&loop_stmt.body, true),
        Statement::ForStatement(loop_stmt) => (&loop_stmt.body, false),
        Statement::ForInStatement(loop_stmt) => (&loop_stmt.body, false),
        Statement::ForOfStatement(loop_stmt) => (&loop_stmt.body, false),
        _ => return,
    };
    let entry = clone_at(active, body.span().start);
    let mut body_holds = entry.clone();
    cover_one(body, owner, &mut body_holds, out, seen);
    let acquired: Vec<Hold> = body_holds
        .iter()
        .filter(|hold| {
            entry
                .iter()
                .all(|prev| prev.connect_call_start != hold.connect_call_start)
        })
        .cloned()
        .collect();
    if !acquired.is_empty() {
        let mut again = union_holds(
            clone_at(&entry, body.span().start),
            reset_at(acquired, body.span().start),
            body.span().start,
        );
        cover_one(body, owner, &mut again, out, seen);
    }
    let after = if always_enters {
        body_holds
    } else {
        union_holds(entry, body_holds, stmt.span().end)
    };
    *active = reset_at(after, stmt.span().end);
}

fn cover_switch(
    switch_stmt: &SwitchStatement<'_>,
    active: &mut Vec<Hold>,
    owner: Option<CallableId>,
    out: &mut Vec<HeldClientCheckout>,
    seen: &mut FxHashSet<usize>,
) {
    if !switch_stmt.cases.iter().all(case_terminated) {
        active.clear();
        return;
    }
    let entry = clone_at(active, switch_stmt.span.start);
    let mut acc = Vec::new();
    for case in &switch_stmt.cases {
        let mut holds = clone_at(&entry, case.span.start);
        cover_statements(&case.consequent, owner, &mut holds, out, seen);
        acc = union_holds(acc, holds, switch_stmt.span.end);
    }
    if !switch_stmt.cases.iter().any(|case| case.test.is_none()) {
        acc = union_holds(acc, entry, switch_stmt.span.end);
    }
    *active = reset_at(acc, switch_stmt.span.end);
}

fn case_terminated(case: &SwitchCase<'_>) -> bool {
    case.consequent.last().is_some_and(is_abrupt)
}

fn cover_one(
    stmt: &Statement<'_>,
    owner: Option<CallableId>,
    active: &mut Vec<Hold>,
    out: &mut Vec<HeldClientCheckout>,
    seen: &mut FxHashSet<usize>,
) {
    if let Statement::BlockStatement(block) = stmt {
        cover_statements(&block.body, owner, active, out, seen);
    } else {
        cover_statements(std::slice::from_ref(stmt), owner, active, out, seen);
    }
}
