use super::{
    calls,
    lineage::{Bindings, Classes, Lineage},
    Expr, Reader, Stmt,
};
use ruff_text_size::{Ranged, TextSize};
use std::collections::BTreeMap;
use std::rc::Rc;

pub(super) mod assigned;
mod flow;
mod scan;

#[derive(Clone)]
pub(super) struct Declaration<'a> {
    pub assigned: assigned::Assigned,
    pub stmt: &'a Stmt,
    pub bindings: Bindings,
    pub guard: Option<TextSize>,
    pub lineage: Option<Rc<Lineage<'a>>>,
    pub candidate: Candidate,
    pub certain: bool,
    pub dynamic: bool,
    assignment_gap: Option<usize>,
    ambiguous: bool,
    fixture: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Candidate {
    Data,
    Hook,
    Test,
}

struct Scope<'a, 's> {
    last: BTreeMap<&'a str, Declaration<'a>>,
    classes: &'s mut Classes<'a>,
    module: Option<&'s Bindings>,
}

impl<'a> Scope<'a, '_> {
    fn write(
        &mut self,
        name: &'a str,
        stmt: &'a Stmt,
        reader: &mut Reader,
        guard: Option<TextSize>,
    ) -> bool {
        let mut lineage = None;
        let mut bindings = Bindings::new();
        let mut assigned = assigned::Assigned::default();
        let value = match stmt {
            Stmt::Assign(a) => Some(a.value.as_ref()),
            Stmt::AnnAssign(a) => a.value.as_deref(),
            _ => None,
        };
        let dynamic = value.is_some_and(|value| !value.is_literal_expr());
        let mut fixture = false;
        let mut candidate = match stmt {
            Stmt::FunctionDef(f) => {
                bindings = reader.imports.clone();
                fixture = reader.is_fixture(f);
                if name.starts_with("test") && !fixture {
                    Candidate::Test
                } else if self.module.is_none() && calls::module_hook(f)
                    || self.module.is_some()
                        && (calls::pytest_hook(f) || reader.unittest && calls::lifecycle(f, true))
                {
                    Candidate::Hook
                } else {
                    Candidate::Data
                }
            }
            Stmt::ClassDef(c) => {
                // Python resolves bases now, even when a later write hides this name.
                let (key, defined) = self.classes.define(reader, c, self.module);
                reader.imports.insert(name.to_owned(), key);
                assigned = defined.order[0].assigned.clone();
                if !reader.unittest && defined.collected(name) {
                    lineage = Some(defined);
                    Candidate::Test
                } else {
                    Candidate::Data
                }
            }
            _ => Candidate::Data,
        };
        let mut ambiguous = false;
        if let Some(prior) = self.last.get(name) {
            if value.is_some_and(|v| assigned::preserves(v, name, prior.candidate)) {
                if let Stmt::ClassDef(class) = prior.stmt {
                    reader
                        .imports
                        .insert(name.to_owned(), super::lineage::key(class));
                }
                return false;
            }
            // A dynamic assignment can still return the prior definition.
            if guard.is_some() && (prior.ambiguous || prior.guard != guard)
                || dynamic && prior.candidate != Candidate::Data
            {
                candidate = candidate.max(prior.candidate);
                ambiguous = true;
            }
        }
        self.last.insert(
            name,
            Declaration {
                assigned,
                stmt,
                bindings,
                lineage,
                guard,
                candidate,
                certain: guard.is_none(),
                dynamic,
                assignment_gap: None,
                ambiguous,
                fixture,
            },
        );
        true
    }
}

impl Reader<'_> {
    pub(super) fn declarations<'a>(
        &mut self,
        body: &'a [Stmt],
        classes: &mut Classes<'a>,
        module: Option<&Bindings>,
    ) -> Vec<(&'a str, Declaration<'a>)> {
        let mut scope = Scope {
            last: BTreeMap::new(),
            classes,
            module,
        };
        let mut flow = flow::Flow::default();
        scope.scan(self, body, None, &mut flow);
        let outcomes = flow.finish();
        let mut selected: Vec<_> = scope
            .last
            .into_iter()
            .filter_map(|(name, mut decl)| {
                let outcome = outcomes.get(name)?;
                // A guarded deletion can remove the last write while an
                // earlier definition survives on another path.
                if outcome.writes.is_empty()
                    || !decl.ambiguous && !outcome.writes.contains(&decl.stmt.start())
                {
                    return None;
                }
                if !assigned::test_name(name) {
                    decl.assignment_gap = None;
                }
                decl.certain = outcome.certain;
                Some((name, decl))
            })
            .collect();
        selected.sort_by_key(|(_, decl)| decl.stmt.start());
        selected
    }

    pub(super) fn ambiguous(&mut self, decl: &Declaration) -> bool {
        if let Some(line) = decl.assignment_gap {
            self.assignment_gap(line);
            return true;
        }
        if !decl.ambiguous {
            return false;
        }
        self.uncertainty(decl, decl.candidate);
        true
    }

    pub(super) fn inherited_ambiguous(&mut self, decl: &Declaration, candidate: Candidate) {
        self.uncertainty(decl, candidate);
    }

    fn uncertainty(&mut self, decl: &Declaration, candidate: Candidate) {
        let line = self.line(decl.stmt);
        if candidate == Candidate::Test {
            let message = if decl.guard.is_none() {
                "Dynamic reassignment makes test selection uncertain. Check which definition is collected."
            } else {
                "Conditional redefinition makes test selection uncertain. Check which definition is collected."
            };
            self.cases.body_gaps.insert(line, message);
        }
        if candidate != Candidate::Data {
            let message = if decl.guard.is_none() {
                "Dynamic reassignment makes skip detection uncertain. Check which definition is collected."
            } else {
                "Conditional redefinition makes skip detection uncertain. Check which definition is collected."
            };
            self.cases.skip_gaps.insert(line, message);
        }
    }
}
