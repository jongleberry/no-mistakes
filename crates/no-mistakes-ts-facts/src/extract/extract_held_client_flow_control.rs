use super::extract_held_client_flow::Flow;
use super::extract_held_client_flow_exits::{Exit, Exits};
use super::extract_held_client_hold::{clone_at, extend, flush, reset_at, union_holds, Hold};
use oxc_ast::ast::{Expression, Statement, SwitchStatement};
use oxc_span::GetSpan;

#[path = "extract_held_client_loop_head.rs"]
mod loop_head;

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
            Statement::IfStatement(branch) => {
                self.cover_until(active, branch.test.span().end);
                let mut then_holds = clone_at(active, branch.consequent.span().start);
                let then_normal = self.one(&branch.consequent, &mut then_holds, exits);
                // A live checkout is truthy. Its path cannot also reach the
                // second connect after an if (client) break on replay.
                if let Expression::Identifier(id) = &branch.test {
                    active.retain(|hold| !hold.names.iter().any(|name| name == id.name.as_str()));
                }
                let else_normal = branch.alternate.as_ref().is_none_or(|alt| {
                    *active = clone_at(active, alt.span().start);
                    self.one(alt, active, exits)
                });
                *active = union_holds(then_holds, std::mem::take(active), span.end);
                then_normal || else_normal
            }
            Statement::TryStatement(stmt) => self.cover_try(stmt, active, exits),
            Statement::SwitchStatement(stmt) => self.cover_switch(stmt, active, exits),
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
                self.scoped(locals, span.end, active, exits, |flow, holds, paths| {
                    flow.cover_loop(stmt, holds, paths, label)
                })
            }
        }
    }

    fn cover_until(&mut self, active: &mut [Hold], end: u32) {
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
            self.loop_update(stmt, &mut next, exits);
            self.revisit_loop(stmt, body, active, &next, &mut paths);
            paths.take(Exit::Continue(None));
            if let Some(name) = label {
                paths.take(Exit::Continue(Some(name.to_owned())));
            }
        }
        if let Statement::DoWhileStatement(stmt) = stmt {
            next = reset_at(next, stmt.test.span().start);
            self.cover_until(&mut next, stmt.test.span().end);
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
                    prior.connect_call_start != hold.connect_call_start || prior.names != hold.names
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
        self.one(body, &mut holds, paths);
        self.replaying_loop = false;
    }

    fn cover_switch(
        &mut self,
        stmt: &SwitchStatement<'_>,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
    ) -> bool {
        self.cover_until(active, stmt.discriminant.span().end);
        let end = stmt.span.end;
        let mut fallthrough = Vec::new();
        let mut paths = Exits::default();
        let mut normal = true;
        for case in &stmt.cases {
            let start = case.span.start;
            let mut entry = clone_at(active, start);
            let consequent_start = case.test.as_ref().map_or(start, |test| test.span().end);
            self.cover_until(&mut entry, consequent_start);
            fallthrough = union_holds(fallthrough, entry, consequent_start);
            normal = self.list(&case.consequent, &mut fallthrough, &mut paths);
        }
        let broke = take_join(&mut fallthrough, &mut paths, Exit::Break(None), end);
        let no_match = stmt.cases.iter().all(|case| case.test.is_some());
        if no_match {
            fallthrough = union_holds(fallthrough, std::mem::take(active), end);
        }
        exits.append(paths, end);
        *active = reset_at(fallthrough, end);
        normal || broke || no_match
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
