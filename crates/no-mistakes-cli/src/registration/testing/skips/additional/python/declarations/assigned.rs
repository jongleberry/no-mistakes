mod arguments;
mod resolution;
use super::{Candidate, Declaration, Expr, Reader, Scope, Stmt};
use arguments::Targets;
use resolution::resolve;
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
        let mut targets = Targets {
            items: targets,
            gap: None,
        };
        let decorated = self.decorated(reader, value, &mut targets, guard);
        reader.bind_global(stmt);
        for name in targets.names() {
            if let Some((decl, _)) = decorated
                .as_ref()
                .filter(|(_, only)| only.is_none_or(|source| source == name))
            {
                self.install(reader, name, decl.clone(), flow);
            } else if self.write(name, stmt, reader, guard) {
                // Delay uncertainty until collection so an overwrite or deletion clears it.
                if targets.gap.is_some() && arguments::test_name(name) {
                    if let Some(decl) = self.last.get_mut(name) {
                        decl.assignment_gap = targets.gap;
                    }
                }
                flow.write(name, stmt.start());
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
        targets: &mut Targets,
        guard: Option<TextSize>,
    ) -> Option<(Declaration<'a>, Option<&'a str>)> {
        if let Expr::If(branch) = value {
            if let Expr::BooleanLiteral(test) = branch.test.as_ref() {
                let arm = if test.value {
                    &branch.body
                } else {
                    &branch.orelse
                };
                return self.decorated(reader, arm, targets, guard);
            }
            for arm in [&branch.body, &branch.orelse] {
                self.decorated(reader, arm, targets, Some(value.start()));
            }
            return None;
        }
        let mut decorators = Vec::new();
        let mut inner = value;
        while let Expr::Call(call) = inner {
            let arg = self.argument(reader, call, targets)?;
            decorators.push(call.func.as_ref());
            inner = arg;
        }
        self.apply_decorators(reader, value, targets, guard, inner, decorators)
    }

    fn apply_decorators(
        &self,
        reader: &mut Reader,
        value: &Expr,
        targets: &mut Targets,
        guard: Option<TextSize>,
        inner: &'a Expr,
        decorators: Vec<&Expr>,
    ) -> Option<(Declaration<'a>, Option<&'a str>)> {
        let source = resolution::root_name(inner)?;
        let Some(prior) = self.last.get(source) else {
            if reader.imports.contains_key(source)
                && targets.names().any(arguments::test_name)
                && resolve(reader, decorators, false).is_some_and(|(marks, _)| !marks.is_empty())
            {
                targets.gap = Some(reader.line(value));
            }
            return None;
        };
        if !inner.is_name_expr() {
            return None;
        }
        if decorators.is_empty() && prior.assignment_gap.is_some() {
            targets.gap = prior.assignment_gap;
            return None;
        }
        let class = matches!(prior.stmt, Stmt::ClassDef(_));
        if prior.fixture
            || prior.candidate == Candidate::Hook && !targets.test_alias(source)
            || decorators.is_empty() && (class || targets.contains(source))
            || (!class && !matches!(prior.stmt, Stmt::FunctionDef(_)))
        {
            return None;
        }
        let same = targets.contains(source);
        let resolved = resolve(reader, decorators, same);
        if resolved.is_none() || guard != prior.guard || prior.ambiguous {
            let marked = matches!(&resolved, Some((marks, _)) if !marks.is_empty());
            if !same && marked && prior.candidate == Candidate::Test {
                reader.assignment_gap(reader.line(value));
            } else if targets.test_alias(source) {
                targets.gap = Some(reader.line(value));
            }
            return None;
        }
        let (marks, opaque) = resolved?;
        let mut decl = prior.clone();
        if opaque && targets.test_alias(source) {
            targets.gap = Some(reader.line(value));
        }
        for (line, name) in marks {
            if !class && name.starts_with("unittest.") {
                let copied = decl.assigned.0.borrow().clone();
                decl.assigned = Assigned(Rc::new(RefCell::new(copied)));
            }
            decl.assigned.0.borrow_mut().push((line, name));
        }
        Some((decl, opaque.then_some(source)))
    }
}
