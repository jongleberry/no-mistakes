mod arguments;
use super::{Candidate, Declaration, Expr, Reader, Scope, Stmt};
use ruff_text_size::{Ranged, TextSize};
use std::cell::RefCell;
use std::rc::Rc;

// Keep existing wrapper handling for hooks and non-test helpers.
pub(super) fn preserves(value: &Expr, name: &str, candidate: Candidate) -> bool {
    let same = |e: &Expr| e.as_name_expr().is_some_and(|n| n.id == name);
    same(value)
        || candidate != Candidate::Test
            && value.as_call_expr().is_some_and(|call| {
                call.arguments.args.iter().any(same)
                    || call.arguments.keywords.iter().any(|kw| same(&kw.value))
            })
}

type Mark = (usize, String);

// A pytest mark mutates the object, so any surviving alias sees later marks.
// unittest.skip wraps functions instead, but mutates classes in place.
#[derive(Clone, Default)]
pub(in super::super) struct Assigned(Rc<RefCell<Vec<Mark>>>);

impl Assigned {
    pub(in super::super) fn apply(&self, reader: &mut Reader) -> bool {
        let mut params = false;
        for (line, name) in self.0.borrow().iter() {
            params |= reader.resolved_mark(*line, name, false);
        }
        params
    }
}

impl<'a> Scope<'a, '_> {
    pub(super) fn assignment(
        &mut self,
        reader: &mut Reader,
        stmt: &'a Stmt,
        guard: Option<TextSize>,
        flow: &mut super::flow::Flow<'a>,
    ) {
        let (targets, value): (&[Expr], _) = match stmt {
            Stmt::Assign(a) => (&a.targets, a.value.as_ref()),
            Stmt::AnnAssign(a) => {
                let Some(value) = a.value.as_deref() else {
                    return;
                };
                (std::slice::from_ref(&a.target), value)
            }
            _ => return,
        };
        // Python evaluates the RHS once, before rebinding any target.
        let decorated = targets
            .iter()
            .filter_map(Expr::as_name_expr)
            .max_by_key(|n| n.id.starts_with("test") || n.id.starts_with("Test"))
            .and_then(|n| self.decorated(reader, value, &n.id, guard));
        reader.bind_global(stmt);
        for name in targets.iter().filter_map(Expr::as_name_expr) {
            if let Some(decl) = &decorated {
                self.install(reader, &name.id, decl.clone(), flow);
            } else if self.write(&name.id, stmt, reader, guard) {
                flow.write(&name.id, stmt.start());
            }
        }
    }

    fn install(
        &mut self,
        reader: &mut Reader,
        name: &'a str,
        mut decl: Declaration<'a>,
        flow: &mut super::flow::Flow<'a>,
    ) {
        if let Stmt::ClassDef(class) = decl.stmt {
            decl.lineage = self.classes.assigned_class(class, name, reader.unittest);
            decl.candidate = if decl.lineage.is_some() {
                Candidate::Test
            } else {
                Candidate::Data
            };
            reader
                .imports
                .insert(name.to_owned(), super::super::lineage::key(class));
        } else {
            decl.candidate = if name.starts_with("test") {
                Candidate::Test
            } else {
                Candidate::Data
            };
            reader.imports.remove(name);
        }
        flow.write(name, decl.stmt.start());
        self.last.insert(name, decl);
    }

    fn decorated(
        &self,
        reader: &mut Reader,
        value: &'a Expr,
        target: &str,
        guard: Option<TextSize>,
    ) -> Option<Declaration<'a>> {
        if let Expr::If(branch) = value {
            if let Expr::BooleanLiteral(test) = branch.test.as_ref() {
                let arm = if test.value {
                    &branch.body
                } else {
                    &branch.orelse
                };
                return self.decorated(reader, arm, target, guard);
            }
            for arm in [&branch.body, &branch.orelse] {
                self.decorated(reader, arm, target, Some(value.start()));
            }
            return None;
        }
        let mut decorators = Vec::new();
        let mut inner = value;
        while let Expr::Call(call) = inner {
            let arg = self.argument(reader, call, target)?;
            decorators.push(call.func.as_ref());
            inner = arg;
        }
        let source = inner.as_name_expr()?.id.as_str();
        let prior = self.last.get(source)?;
        let class = matches!(prior.stmt, Stmt::ClassDef(_));
        if decorators.is_empty() || (!class && !matches!(prior.stmt, Stmt::FunctionDef(_))) {
            return None;
        }
        if !class && prior.candidate != Candidate::Test && !target.starts_with("test") {
            return None;
        }
        let mut decl = prior.clone();
        let marks = resolve(reader, decorators, source == target);
        if marks.is_none() || guard != decl.guard || decl.ambiguous {
            if source != target
                && (target.starts_with("test")
                    || target.starts_with("Test")
                    || marks.is_some() && decl.candidate == Candidate::Test)
            {
                reader.assignment_gap(value);
            }
            return None;
        }
        for (line, name) in marks? {
            if !class && name.starts_with("unittest.") {
                let copied = decl.assigned.0.borrow().clone();
                decl.assigned = Assigned(Rc::new(RefCell::new(copied)));
            }
            decl.assigned.0.borrow_mut().push((line, name));
        }
        if source != target && !class && !target.starts_with("test") {
            return None;
        }
        Some(decl)
    }
}

// For f = deco(f), inspect the same body and known marks as @deco.
// An opaque wrapper does not establish identity under a second name.
fn resolve(reader: &Reader, decorators: Vec<&Expr>, same_name: bool) -> Option<Vec<Mark>> {
    let mut marks = Vec::new();
    for decorator in decorators.into_iter().rev() {
        let name = reader
            .alias(decorator)
            .unwrap_or_else(|| reader.name(decorator));
        if decorator.is_if_expr() || name == super::super::marks::UNKNOWN {
            return None;
        }
        if name == "functools.wraps" {
            continue;
        }
        if super::super::marks::is_decorator(&name) {
            marks.push((reader.line(decorator), name));
        } else if !same_name {
            return None;
        }
    }
    Some(marks)
}
