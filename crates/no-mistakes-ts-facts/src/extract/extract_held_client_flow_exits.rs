use super::extract_held_client_flow::{statement_locals, Flow};
use super::extract_held_client_hold::{clone_at, reset_at, union_holds, Hold};
use oxc_ast::ast::Statement;
use oxc_span::GetSpan;

#[path = "extract_held_client_flow_try.rs"]
mod flow_try;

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
        let locals = statement_locals(statements);
        let end = statements.last().map_or(0, |stmt| stmt.span().end);
        self.scoped(
            Some(statements.as_ptr() as usize),
            locals,
            end,
            active,
            exits,
            |flow, holds, paths| flow.statements(statements, holds, paths),
        )
    }

    pub(super) fn scoped(
        &mut self,
        key: Option<usize>,
        locals: Vec<&str>,
        at: u32,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
        walk: impl FnOnce(&mut Self, &mut Vec<Hold>, &mut Exits) -> bool,
    ) -> bool {
        if locals.is_empty() {
            return walk(self, active, exits);
        }
        // Hide only the shadowed aliases. Another name may still release
        // the checkout before this scope ends, even on an abrupt exit.
        let mut hidden = Vec::new();
        for hold in active.iter_mut() {
            hold.names.retain(|name| {
                let visible = !locals.contains(&name.as_str());
                if !visible {
                    hidden.push((hold.connect_call_start, name.clone()));
                }
                visible
            });
            for (start, name) in &hidden {
                if *start == hold.connect_call_start && !hold.hidden.contains(name) {
                    hold.hidden.push(name.clone());
                }
            }
        }
        // Conditional aliases and their predicates are bound to the same
        // lexical names: a shadowed entry key or name cannot resolve inside
        // this scope, and one created inside dies with its binding.
        // A hidden alias still depends on the other, visible binding. A write
        // to either outer binding invalidates the proof on every exit.
        let versions =
            |flow: &Self, entry: &super::extract_held_client_branch::ConditionalAlias| {
                [&entry.name, &entry.key].map(|name| flow.write_counts.get(name).copied())
            };
        let mut hidden_entries = Vec::new();
        for hold in active.iter_mut() {
            hold.conditional.retain(|entry| {
                let visible =
                    !locals.contains(&entry.name.as_str()) && !locals.contains(&entry.key.as_str());
                if !visible {
                    hidden_entries.push((
                        hold.connect_call_start,
                        entry.clone(),
                        versions(self, entry),
                    ));
                }
                visible
            });
        }
        let mut paths = Exits::default();
        let before = self.out.len();
        let inherited = super::extract_held_client_block_scopes::inherited_hidden(active);
        // Give each lexical local its own counter. Restore the outer counters
        // before checking hidden aliases, including on abrupt exits.
        let outer_objects: Vec<_> = locals
            .iter()
            .filter_map(|name| self.object_constants.take(*name))
            .collect();
        let outer: Vec<_> = locals
            .iter()
            .filter_map(|name| self.write_counts.remove_entry(*name))
            .collect();
        let normal = walk(self, active, &mut paths);
        for name in &locals {
            self.object_constants.remove(*name);
            self.write_counts.remove(*name);
        }
        self.object_constants.extend(outer_objects);
        self.write_counts.extend(outer);
        self.bindings
            .record(key, &locals, before, &self.out[before..], &inherited);
        hidden_entries.retain(|(_, entry, before)| versions(self, entry) == *before);
        for hold in active
            .iter_mut()
            .chain(paths.0.iter_mut().flat_map(|(_, holds)| holds))
        {
            hold.names.retain(|name| !locals.contains(&name.as_str()));
            hold.conditional.retain(|entry| {
                !locals.contains(&entry.name.as_str()) && !locals.contains(&entry.key.as_str())
            });
            for (start, name) in &hidden {
                if *start == hold.connect_call_start {
                    hold.names.push(name.clone());
                    hold.hidden.retain(|hidden| hidden != name);
                }
            }
            for (start, entry, _) in &hidden_entries {
                if *start == hold.connect_call_start {
                    hold.conditional.push(entry.clone());
                }
            }
        }
        exits.append(paths, at);
        normal
    }
}
