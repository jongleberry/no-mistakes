use super::extract_held_client_flow::{lexical_names, Flow};
use super::extract_held_client_flow_exits::{Exit, Exits};
use super::extract_held_client_hold::{clone_at, extend, flush, reset_at, union_holds, Hold};
use oxc_ast::ast::{ForStatementInit, ForStatementLeft, Statement, SwitchStatement};
use oxc_span::GetSpan;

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
                let head = match stmt {
                    Statement::ForStatement(stmt) => match &stmt.init {
                        Some(ForStatementInit::VariableDeclaration(decl)) => Some(decl.as_ref()),
                        _ => None,
                    },
                    Statement::ForOfStatement(stmt) => loop_declaration(&stmt.left),
                    Statement::ForInStatement(stmt) => loop_declaration(&stmt.left),
                    _ => None,
                };
                let locals: Vec<_> = head.into_iter().flat_map(lexical_names).collect();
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
        self.cover_until(active, body.span().start);
        let mut next = clone_at(active, body.span().start);
        let mut paths = Exits::default();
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
            self.revisit_loop(body, active, &next);
        }
        if let Statement::DoWhileStatement(stmt) = stmt {
            next = reset_at(next, stmt.test.span().start);
            self.cover_until(&mut next, stmt.test.span().end);
        }
        if !always_enters {
            next = union_holds(next, std::mem::take(active), end);
        }
        let broke = take_join(&mut next, &mut paths, Exit::Break(None), end);
        exits.append(paths, end);
        *active = reset_at(next, end);
        !always_enters || repeats || broke
    }

    fn revisit_loop(&mut self, body: &Statement<'_>, entry: &[Hold], back_edge: &[Hold]) {
        if self.replaying_loop
            || !back_edge.iter().any(|hold| {
                entry
                    .iter()
                    .all(|prior| prior.connect_call_start != hold.connect_call_start)
            })
        {
            return;
        }
        // Only check sites reached on another iteration. Do not replay loops
        // recursively or carry those extra paths into the enclosing flow.
        self.replaying_loop = true;
        let mut holds = clone_at(back_edge, body.span().start);
        self.one(body, &mut holds, &mut Exits::default());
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

fn loop_declaration<'a>(
    left: &'a ForStatementLeft<'a>,
) -> Option<&'a oxc_ast::ast::VariableDeclaration<'a>> {
    match left {
        ForStatementLeft::VariableDeclaration(decl) => Some(decl),
        _ => None,
    }
}
