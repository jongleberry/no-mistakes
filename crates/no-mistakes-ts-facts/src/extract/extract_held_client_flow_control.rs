use super::extract_held_client_binding::invalidate_expression_writes;
use super::extract_held_client_flow::Flow;
use super::extract_held_client_flow_exits::{Exit, Exits};
use super::extract_held_client_hold::{clone_at, extend, flush, reset_at, union_holds, Hold};
use oxc_ast::ast::Statement;
use oxc_span::GetSpan;

#[path = "extract_held_client_loop_head.rs"]
pub(super) mod loop_head;
#[path = "extract_held_client_switch.rs"]
mod switch_flow;

impl Flow<'_> {
    pub(super) fn control(
        &mut self,
        stmt: &Statement<'_>,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
        label: Option<&str>,
    ) -> bool {
        let span = stmt.span();
        extend(active, span.start);
        flush(active, self.owner, self.out);
        match stmt {
            Statement::IfStatement(branch) => self.cover_if(branch, active, exits, span.end),
            Statement::TryStatement(stmt) => self.cover_try(stmt, active, exits),
            Statement::SwitchStatement(stmt) => {
                self.cover_until(active, stmt.discriminant.span().end);
                invalidate_expression_writes(&mut self.write_counts, active, &stmt.discriminant);
                let locals = switch_flow::locals(stmt);
                self.scoped(
                    None,
                    locals,
                    span.end,
                    active,
                    exits,
                    |flow, holds, paths| flow.cover_switch(stmt, holds, paths),
                )
            }
            Statement::LabeledStatement(stmt) => {
                let name = stmt.label.name.as_str();
                let mut paths = Exits::default();
                let normal = if loop_body(&stmt.body).is_some() {
                    self.control(&stmt.body, active, &mut paths, Some(name))
                } else {
                    self.one(&stmt.body, active, &mut paths)
                };
                let broke = take_join(
                    active,
                    &mut paths,
                    Exit::Break(Some(name.to_owned())),
                    span.end,
                );
                exits.append(paths, span.end);
                normal || broke
            }
            _ => {
                let locals = loop_head::names(stmt);
                self.scoped(
                    None,
                    locals,
                    span.end,
                    active,
                    exits,
                    |flow, holds, paths| flow.cover_loop(stmt, holds, paths, label),
                )
            }
        }
    }

    pub(super) fn cover_until(&mut self, active: &mut [Hold], end: u32) {
        extend(active, end);
        flush(active, self.owner, self.out);
    }

    fn cover_loop(
        &mut self,
        stmt: &Statement<'_>,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
        label: Option<&str>,
    ) -> bool {
        let Some(body) = loop_body(stmt) else {
            return true;
        };
        let end = stmt.span().end;
        let always_enters = matches!(stmt, Statement::DoWhileStatement(_));
        let testless = matches!(stmt, Statement::ForStatement(stmt) if stmt.test.is_none());
        self.initialize_loop(stmt, active, exits, body.span().start);
        let mut next = clone_at(active, body.span().start);
        let mut paths = Exits::default();
        self.iteration_target(stmt, &mut next, body.span().start);
        let completed = self.one(body, &mut next, &mut paths);
        let continued = take_join(&mut next, &mut paths, Exit::Continue(None), body.span().end);
        let continued_label = label.is_some_and(|name| {
            take_join(
                &mut next,
                &mut paths,
                Exit::Continue(Some(name.to_owned())),
                body.span().end,
            )
        });
        let repeats = completed || continued || continued_label;
        if repeats {
            self.cross_header(stmt, &mut next, exits);
            // A client acquired in the body can first reach the implicit
            // iterator suspension on the next request for a value.
            if let Statement::ForOfStatement(iter) = stmt {
                if iter.r#await {
                    let at = iter.right.span().end;
                    self.cover_until(&mut clone_at(&next, at), at + 1);
                }
            }
            self.revisit_loop(stmt, body, active, &next, &mut paths);
            for name in std::iter::once(None).chain(label.map(|name| Some(name.to_owned()))) {
                if let Some(mut holds) = paths.take(Exit::Continue(name)) {
                    // Replay contributes join evidence only. Do not emit duplicate
                    // direct checkout sites or alter the enclosing write counts.
                    let before = self.out.len();
                    let counts = std::mem::take(&mut self.write_counts);
                    self.cross_header(stmt, &mut holds, &mut Exits::default());
                    self.write_counts = counts;
                    self.out.truncate(before);
                }
            }
        }
        if let Statement::DoWhileStatement(stmt) = stmt {
            next = reset_at(next, stmt.test.span().start);
            self.cover_until(&mut next, stmt.test.span().end);
            invalidate_expression_writes(&mut self.write_counts, &mut next, &stmt.test);
        }
        if testless {
            // Only a break reaches the next statement.
            next.clear();
        } else if !always_enters {
            next = union_holds(next, std::mem::take(active), end);
        }
        let broke = take_join(&mut next, &mut paths, Exit::Break(None), end);
        exits.append(paths, end);
        *active = reset_at(next, end);
        broke || (!testless && (!always_enters || repeats))
    }

    fn revisit_loop(
        &mut self,
        stmt: &Statement<'_>,
        body: &Statement<'_>,
        entry: &[Hold],
        back_edge: &[Hold],
        paths: &mut Exits,
    ) {
        if self.replaying_loop
            || !back_edge.iter().any(|hold| {
                entry.iter().all(|prior| {
                    prior.connect_call_start != hold.connect_call_start
                        || prior.names != hold.names
                        || prior.conditional != hold.conditional
                })
            })
        {
            return;
        }
        // A break on the next iteration can carry a newly acquired checkout.
        // Collect its exits in the same scope, without recursively replaying loops.
        self.replaying_loop = true;
        let mut holds = clone_at(back_edge, body.span().start);
        self.iteration_target(stmt, &mut holds, body.span().start);
        // Replay fallthrough and continue both carry newly acquired checkouts.
        if self.one(body, &mut holds, paths) {
            paths.add(Exit::Continue(None), &holds, body.span().end);
        }
        self.replaying_loop = false;
    }
}

fn take_join(active: &mut Vec<Hold>, paths: &mut Exits, kind: Exit, at: u32) -> bool {
    let Some(holds) = paths.take(kind) else {
        return false;
    };
    *active = union_holds(std::mem::take(active), holds, at);
    true
}

pub(super) fn loop_body<'a>(stmt: &'a Statement<'a>) -> Option<&'a Statement<'a>> {
    match stmt {
        Statement::WhileStatement(stmt) => Some(&stmt.body),
        Statement::DoWhileStatement(stmt) => Some(&stmt.body),
        Statement::ForStatement(stmt) => Some(&stmt.body),
        Statement::ForInStatement(stmt) => Some(&stmt.body),
        Statement::ForOfStatement(stmt) => Some(&stmt.body),
        _ => None,
    }
}

#[cfg(test)]
#[path = "extract_held_client_flow_control_tests.rs"]
mod flow_control_tests;
