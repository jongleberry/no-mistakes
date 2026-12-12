use super::extract_held_client_flow::Flow;
use super::extract_held_client_hold::{clone_at, reset_at, union_holds, Hold};
use oxc_ast::ast::{BindingPattern, Statement, TryStatement, VariableDeclarationKind};
use oxc_span::GetSpan;

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Exit {
    Return,
    Throw,
    Break(Option<String>),
    Continue(Option<String>),
}

impl Exit {
    pub(super) fn from_statement(stmt: &Statement<'_>) -> Self {
        match stmt {
            Statement::ReturnStatement(_) => Self::Return,
            Statement::ThrowStatement(_) => Self::Throw,
            Statement::BreakStatement(stmt) => {
                Self::Break(stmt.label.as_ref().map(|label| label.name.to_string()))
            }
            Statement::ContinueStatement(stmt) => {
                Self::Continue(stmt.label.as_ref().map(|label| label.name.to_string()))
            }
            _ => unreachable!("only abrupt statements produce exits"),
        }
    }
}

#[derive(Default)]
pub(super) struct Exits(Vec<(Exit, Vec<Hold>)>);

impl Exits {
    pub(super) fn add(&mut self, kind: Exit, holds: &[Hold], at: u32) {
        if let Some((_, existing)) = self.0.iter_mut().find(|(other, _)| *other == kind) {
            *existing = union_holds(std::mem::take(existing), clone_at(holds, at), at);
        } else {
            self.0.push((kind, clone_at(holds, at)));
        }
    }

    pub(super) fn take(&mut self, kind: Exit) -> Option<Vec<Hold>> {
        let index = self.0.iter().position(|(other, _)| *other == kind)?;
        Some(self.0.remove(index).1)
    }

    pub(super) fn append(&mut self, other: Self, at: u32) {
        for (kind, holds) in other.0 {
            self.add(kind, &holds, at);
        }
    }
}

impl Flow<'_> {
    pub(super) fn list(
        &mut self,
        statements: &[Statement<'_>],
        active: &mut Vec<Hold>,
        exits: &mut Exits,
    ) -> bool {
        let mut locals = Vec::new();
        for stmt in statements {
            if let Statement::VariableDeclaration(decl) = stmt {
                if decl.kind != VariableDeclarationKind::Var {
                    for item in &decl.declarations {
                        if let BindingPattern::BindingIdentifier(id) = &item.id {
                            locals.push(id.name.as_str());
                        }
                    }
                }
            }
        }
        if locals.is_empty() {
            return self.statements(statements, active, exits);
        }

        // A block binding hides its outer namesake on entry. Only surviving
        // checkouts regain those outer names on normal and abrupt exits.
        let mut hidden = Vec::new();
        for hold in active.iter_mut() {
            hold.names.retain(|name| {
                if locals.contains(&name.as_str()) {
                    hidden.push((hold.connect_call_start, name.clone()));
                    return false;
                }
                true
            });
        }
        let mut paths = Exits::default();
        let normal = self.statements(statements, active, &mut paths);
        for hold in active
            .iter_mut()
            .chain(paths.0.iter_mut().flat_map(|(_, holds)| holds))
        {
            hold.names.retain(|name| !locals.contains(&name.as_str()));
            for (start, name) in &hidden {
                if *start == hold.connect_call_start {
                    hold.names.push(name.clone());
                }
            }
        }
        exits.append(paths, statements.last().map_or(0, |stmt| stmt.span().end));
        normal
    }

    pub(super) fn cover_try(
        &mut self,
        stmt: &TryStatement<'_>,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
    ) -> bool {
        let track_outer_throws = self.track_throws;
        self.track_throws = true;
        let mut paths = Exits::default();
        let mut normal = self.list(&stmt.block.body, active, &mut paths);
        let at = stmt.span.end;
        if let Some(handler) = &stmt.handler {
            if let Some(caught) = paths.take(Exit::Throw) {
                let mut caught = reset_at(caught, handler.body.span.start);
                if self.list(&handler.body.body, &mut caught, &mut paths) {
                    *active = union_holds(std::mem::take(active), caught, at);
                    normal = true;
                }
            } else {
                // The catch body still needs ownership of any checkouts it contains.
                self.list(&handler.body.body, &mut Vec::new(), &mut Exits::default());
            }
        }
        self.track_throws = track_outer_throws;
        if let Some(finalizer) = &stmt.finalizer {
            let start = finalizer.span.start;
            // Keep normal and abrupt paths separate. A returning branch can
            // lose an alias that still identifies the client on fallthrough.
            // Only the first input can recursively split again. On a replay
            // join nested inputs conservatively so depth cannot multiply walks.
            let replay = self.replaying_finalizer;
            if replay {
                let joined = paths
                    .0
                    .iter()
                    .fold(clone_at(active, start), |all, (_, holds)| {
                        union_holds(all, clone_at(holds, start), start)
                    });
                for (_, holds) in &mut paths.0 {
                    holds.clone_from(&joined);
                }
                if normal {
                    *active = joined;
                }
            }
            let mut results = Vec::new();
            let mut finish = |holds: &mut Vec<Hold>| {
                let input = reset_at(std::mem::take(holds), start);
                // Equivalent inputs need only one walk, including nested finally blocks.
                for (before, after, falls_through) in &results {
                    if before == &input {
                        holds.clone_from(after);
                        return *falls_through;
                    }
                }
                holds.clone_from(&input);
                self.replaying_finalizer = replay || !results.is_empty();
                let falls_through = self.list(&finalizer.body, holds, exits);
                results.push((input, holds.clone(), falls_through));
                falls_through
            };
            if normal {
                normal = finish(active);
            }
            paths.0.retain_mut(|(_, holds)| finish(holds));
            self.replaying_finalizer = replay;
        }
        exits.append(paths, at);
        *active = reset_at(std::mem::take(active), at);
        normal
    }
}
