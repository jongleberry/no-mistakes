use super::{Reader, Scope, Stmt};
use ruff_python_ast::ExceptHandler;
use ruff_text_size::{Ranged, TextSize};

impl<'a> Scope<'a, '_> {
    pub(super) fn scan(&mut self, reader: &mut Reader, body: &'a [Stmt], guard: Option<TextSize>) {
        for stmt in body {
            match stmt {
                Stmt::FunctionDef(f) => self.write(&f.name, stmt, reader, guard),
                Stmt::ClassDef(c) => {
                    self.write(&c.name, stmt, reader, guard);
                    continue;
                }
                Stmt::Assign(a) => {
                    reader.bind_global(stmt);
                    for target in &a.targets {
                        if let Some(name) = target.as_name_expr() {
                            self.write(&name.id, stmt, reader, guard);
                        }
                    }
                    continue;
                }
                Stmt::AnnAssign(a) if a.value.is_some() => {
                    reader.bind_global(stmt);
                    if let Some(name) = a.target.as_name_expr() {
                        self.write(&name.id, stmt, reader, guard);
                    }
                    continue;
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
