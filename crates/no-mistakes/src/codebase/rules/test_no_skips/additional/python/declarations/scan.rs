use super::flow::Flow;
use super::{Reader, Scope, Stmt};
mod branch;
mod safety;
use ruff_text_size::{Ranged, TextSize};

fn conditional(body: &[Stmt], guard: Option<TextSize>) -> Option<TextSize> {
    body.first().map(Ranged::start).or(guard)
}

fn merge_path<'a>(paths: &mut Option<Flow<'a>>, path: Flow<'a>) {
    if let Some(paths) = paths {
        paths.merge(&path);
    } else {
        *paths = Some(path);
    }
}

impl<'a> Scope<'a, '_> {
    pub(super) fn scan(
        &mut self,
        reader: &mut Reader,
        body: &'a [Stmt],
        guard: Option<TextSize>,
        flow: &mut Flow<'a>,
    ) {
        for stmt in body {
            match stmt {
                Stmt::FunctionDef(f) => {
                    self.write(&f.name, stmt, reader, guard);
                    flow.write(&f.name, stmt.start());
                }
                Stmt::ClassDef(c) => {
                    self.write(&c.name, stmt, reader, guard);
                    flow.write(&c.name, stmt.start());
                    continue;
                }
                Stmt::Assign(a) => {
                    reader.bind_global(stmt);
                    for target in &a.targets {
                        if let Some(name) = target.as_name_expr() {
                            if self.write(&name.id, stmt, reader, guard) {
                                flow.write(&name.id, stmt.start());
                            }
                        }
                    }
                    continue;
                }
                Stmt::AnnAssign(a) if a.value.is_some() => {
                    reader.bind_global(stmt);
                    if let Some(name) = a.target.as_name_expr() {
                        if self.write(&name.id, stmt, reader, guard) {
                            flow.write(&name.id, stmt.start());
                        }
                    }
                    continue;
                }
                Stmt::Delete(delete) => {
                    for target in &delete.targets {
                        if let Some(name) = target.as_name_expr() {
                            flow.delete(&name.id);
                            self.delete(&name.id, guard);
                        }
                    }
                }
                Stmt::If(branch) => {
                    if self.scan_if(reader, branch, guard, flow) {
                        continue;
                    }
                }
                Stmt::Try(t) => {
                    self.scan_try(reader, t, guard, flow);
                    continue;
                }
                Stmt::With(w) => {
                    self.scan(reader, &w.body, guard, flow);
                    continue;
                }
                Stmt::For(loop_) => {
                    let entry = flow.clone();
                    let mut body_flow = entry.clone();
                    self.scan(
                        reader,
                        &loop_.body,
                        conditional(&loop_.body, guard),
                        &mut body_flow,
                    );
                    let mut joined = entry.clone();
                    joined.merge(&body_flow);
                    let mut else_flow = entry;
                    self.scan(
                        reader,
                        &loop_.orelse,
                        conditional(&loop_.orelse, guard),
                        &mut else_flow,
                    );
                    joined.merge(&else_flow);
                    *flow = joined;
                }
                Stmt::While(loop_) => self.scan_while(reader, loop_, guard, flow),
                Stmt::Match(branch) => self.scan_match(reader, branch, guard, flow),
                _ => {}
            }
            reader.bind_global(stmt);
        }
    }

}
