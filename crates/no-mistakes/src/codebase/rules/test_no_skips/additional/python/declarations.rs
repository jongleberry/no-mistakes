use super::{lineage::Bindings, Reader, Stmt};
use ruff_python_ast::ExceptHandler;
use ruff_text_size::{Ranged, TextSize};
use std::collections::BTreeMap;

pub(super) struct Declaration<'a> {
    pub stmt: &'a Stmt,
    pub bindings: Bindings,
    pub guard: Option<TextSize>,
    pub ambiguous: bool,
}

#[derive(Default)]
struct Scope<'a> {
    last: BTreeMap<&'a str, Declaration<'a>>,
}

impl<'a> Scope<'a> {
    fn write(&mut self, name: &'a str, stmt: &'a Stmt, reader: &Reader, guard: Option<TextSize>) {
        // Two writes under the same guard still execute in source order.
        let ambiguous = guard.is_some()
            && self
                .last
                .get(name)
                .is_some_and(|prior| prior.ambiguous || prior.guard != guard);
        let bindings = match stmt {
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => reader.imports.clone(),
            _ => Bindings::new(),
        };
        self.last.insert(
            name,
            Declaration {
                stmt,
                bindings,
                guard,
                ambiguous,
            },
        );
    }

    fn scan(&mut self, reader: &mut Reader, body: &'a [Stmt], guard: Option<TextSize>) {
        for stmt in body {
            match stmt {
                Stmt::FunctionDef(f) => self.write(&f.name, stmt, reader, guard),
                Stmt::ClassDef(c) => {
                    self.write(&c.name, stmt, reader, guard);
                    reader
                        .imports
                        .insert(c.name.to_string(), super::lineage::key(c));
                    continue;
                }
                Stmt::Assign(a) => {
                    for target in &a.targets {
                        if let Some(name) = target.as_name_expr() {
                            self.write(&name.id, stmt, reader, guard);
                        }
                    }
                }
                Stmt::AnnAssign(a) if a.value.is_some() => {
                    if let Some(name) = a.target.as_name_expr() {
                        self.write(&name.id, stmt, reader, guard);
                    }
                }
                Stmt::If(branch) => {
                    let entry = reader.imports.clone();
                    let arms = reader.arms(branch);
                    let definite = arms.last().is_some_and(|a| !a.guarded);
                    for arm in arms {
                        self.scan(
                            reader,
                            arm.body,
                            if arm.guarded || arm.condition.is_none() {
                                arm.body.first().map(Ranged::start)
                            } else {
                                guard
                            },
                        );
                        if !arm.guarded && arm.condition == Some(true) {
                            break;
                        }
                        reader.imports.clone_from(&entry);
                    }
                    if definite {
                        continue;
                    }
                }
                Stmt::Try(t) => {
                    let entry = reader.imports.clone();
                    self.scan(reader, &t.body, t.body.first().map(Ranged::start));
                    self.scan(reader, &t.orelse, t.orelse.first().map(Ranged::start));
                    for ExceptHandler::ExceptHandler(handler) in &t.handlers {
                        reader.imports.clone_from(&entry);
                        self.scan(
                            reader,
                            &handler.body,
                            handler.body.first().map(Ranged::start),
                        );
                    }
                    reader.imports = entry;
                    reader.bind_try(t);
                    self.scan(reader, &t.finalbody, guard);
                    continue;
                }
                Stmt::With(w) => {
                    self.scan(reader, &w.body, guard);
                    continue;
                }
                _ => {}
            }
            reader.bind_global(stmt);
        }
    }
}

impl Reader<'_> {
    pub(super) fn declarations<'a>(&mut self, body: &'a [Stmt]) -> Vec<(&'a str, Declaration<'a>)> {
        let mut scope = Scope::default();
        scope.scan(self, body, None);
        // Evaluate decorators and local bases in source order, then apply MRO shadowing.
        let mut selected: Vec<_> = scope.last.into_iter().collect();
        selected.sort_by_key(|(_, decl)| decl.stmt.start());
        selected
    }

    pub(super) fn ambiguous(&mut self, name: &str, stmt: &Stmt) {
        if name.starts_with("test") || name.starts_with("Test") {
            self.cases.body_gaps.insert(self.line(stmt), "Conditional redefinition makes test selection uncertain. Check which definition is collected.");
        }
        if name.starts_with("test")
            || name.starts_with("Test")
            || matches!(stmt, Stmt::FunctionDef(f) if super::calls::pytest_hook(f) || super::calls::module_hook(f) || super::calls::lifecycle(f,true))
        {
            self.cases.skip_gaps.insert(self.line(stmt), "Conditional redefinition makes skip detection uncertain. Check which definition is collected.");
        }
    }
}
