use super::{
    calls,
    lineage::{Bindings, Classes, Lineage},
    Expr, Reader, Stmt,
};
use ruff_text_size::{Ranged, TextSize};
use std::collections::BTreeMap;
use std::rc::Rc;

mod scan;

pub(super) struct Declaration<'a> {
    pub stmt: &'a Stmt,
    pub bindings: Bindings,
    pub guard: Option<TextSize>,
    pub lineage: Option<Rc<Lineage<'a>>>,
    candidate: Candidate,
    ambiguous: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Candidate {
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
    ) {
        let mut lineage = None;
        let mut bindings = Bindings::new();
        let mut candidate = match stmt {
            Stmt::FunctionDef(f) => {
                bindings = reader.imports.clone();
                if reader.is_test(f) {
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
                if !reader.unittest && defined.collected(c) {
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
            let value = match stmt {
                Stmt::Assign(a) => Some(a.value.as_ref()),
                Stmt::AnnAssign(a) => a.value.as_deref(),
                _ => None,
            };
            if value.is_some_and(|v| wraps(v, name)) {
                if let Stmt::ClassDef(class) = prior.stmt {
                    reader
                        .imports
                        .insert(name.to_owned(), super::lineage::key(class));
                }
                return;
            }
            // A dynamic assignment can still return the prior definition.
            if guard.is_some() && (prior.ambiguous || prior.guard != guard)
                || value.is_some_and(|v| !v.is_literal_expr()) && prior.candidate != Candidate::Data
            {
                candidate = candidate.max(prior.candidate);
                ambiguous = true;
            }
        }
        self.last.insert(
            name,
            Declaration {
                stmt,
                bindings,
                lineage,
                guard,
                candidate,
                ambiguous,
            },
        );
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
        scope.scan(self, body, None);
        // Evaluate decorators and local bases in source order, then apply MRO shadowing.
        let mut selected: Vec<_> = scope.last.into_iter().collect();
        selected.sort_by_key(|(_, decl)| decl.stmt.start());
        selected
    }

    pub(super) fn ambiguous(&mut self, decl: &Declaration) -> bool {
        if !decl.ambiguous {
            return false;
        }
        let line = self.line(decl.stmt);
        if decl.candidate == Candidate::Test {
            let message = if decl.guard.is_none() {
                "Dynamic reassignment makes test selection uncertain. Check which definition is collected."
            } else {
                "Conditional redefinition makes test selection uncertain. Check which definition is collected."
            };
            self.cases.body_gaps.insert(line, message);
        }
        if decl.candidate != Candidate::Data {
            let message = if decl.guard.is_none() {
                "Dynamic reassignment makes skip detection uncertain. Check which definition is collected."
            } else {
                "Conditional redefinition makes skip detection uncertain. Check which definition is collected."
            };
            self.cases.skip_gaps.insert(line, message);
        }
        true
    }
}

// Explicit decorator application preserves the source we inspect, just like @wrap.
fn wraps(value: &Expr, name: &str) -> bool {
    let same = |e: &Expr| e.as_name_expr().is_some_and(|n| n.id == name);
    same(value)
        || value.as_call_expr().is_some_and(|call| {
            call.arguments.args.iter().any(same)
                || call.arguments.keywords.iter().any(|kw| same(&kw.value))
        })
}
