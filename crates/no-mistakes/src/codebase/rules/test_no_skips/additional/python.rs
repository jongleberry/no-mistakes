use super::{native, AllowKind, Cases};
use ruff_python_ast::visitor::Visitor;
mod calls;
use ruff_python_ast::{Expr, ModModule, Stmt, StmtFunctionDef};
use ruff_text_size::Ranged;
use std::collections::BTreeMap;

struct Reader<'a> {
    source: &'a str,
    starts: Vec<usize>,
    imports: BTreeMap<String, String>,
    cases: Cases,
    guarded: bool,
    unittest: bool,
}

pub(super) fn collect(module: &ModModule, source: &str) -> Cases {
    let mut reader = Reader {
        source,
        starts: std::iter::once(0)
            .chain(source.match_indices('\n').map(|(i, _)| i + 1))
            .collect(),
        imports: BTreeMap::new(),
        cases: Cases::default(),
        guarded: false,
        unittest: false,
    };
    // A module mark also applies to tests defined before the assignment.
    let mut parametrized = false;
    for stmt in &module.body {
        match stmt {
            Stmt::Import(import) => {
                for a in &import.names {
                    reader.imports.insert(
                        a.asname.as_ref().unwrap_or(&a.name).to_string(),
                        a.name.to_string(),
                    );
                }
            }
            Stmt::ImportFrom(import) if import.level == 0 => {
                if let Some(module) = &import.module {
                    for a in &import.names {
                        reader.imports.insert(
                            a.asname.as_ref().unwrap_or(&a.name).to_string(),
                            format!("{module}.{}", a.name),
                        );
                    }
                }
            }
            _ => parametrized |= reader.assignment_mark(stmt),
        }
    }
    for stmt in &module.body {
        match stmt {
            Stmt::FunctionDef(f) => reader.function(f, parametrized),
            Stmt::ClassDef(class) => {
                reader.unittest = class
                    .bases()
                    .iter()
                    .any(|b| reader.name(b) == "unittest.TestCase");
                if reader.unittest || class.name.starts_with("Test") {
                    let mut params = parametrized;
                    for d in &class.decorator_list {
                        params |= reader.mark(&d.expression);
                    }
                    for item in &class.body {
                        params |= reader.assignment_mark(item);
                    }
                    for item in &class.body {
                        if let Stmt::FunctionDef(f) = item {
                            reader.function(f, params);
                        }
                    }
                }
                reader.unittest = false;
            }
            Stmt::Expr(expr) if reader.name(&expr.value) == "pytest.skip" => {
                reader.visit_stmt(stmt);
            }
            _ => {}
        }
    }
    reader.cases
}

impl Reader<'_> {
    fn assignment_mark(&mut self, stmt: &Stmt) -> bool {
        let Stmt::Assign(a) = stmt else {
            return false;
        };
        a.targets
            .iter()
            .any(|e| e.as_name_expr().is_some_and(|n| n.id == "pytestmark"))
            && self.mark(&a.value)
    }

    fn line(&self, node: &impl Ranged) -> usize {
        self.starts
            .partition_point(|i| *i <= node.start().to_usize())
    }

    fn name(&self, expr: &Expr) -> String {
        match expr {
            Expr::Call(c) => self.name(&c.func),
            Expr::Name(n) => self.imports.get(n.id.as_str()).cloned().unwrap_or_default(),
            Expr::Attribute(a) => format!("{}.{}", self.name(&a.value), a.attr),
            _ => String::new(),
        }
    }

    fn mark(&mut self, expr: &Expr) -> bool {
        let name = self.name(expr);
        let kind = match name.as_str() {
            "pytest.mark.parametrize" => return true,
            "pytest.mark.skip" | "unittest.skip" => AllowKind::Skip,
            "pytest.mark.skipif" | "unittest.skipIf" | "unittest.skipUnless" => {
                AllowKind::Conditional
            }
            "pytest.mark.xfail"
                if expr.as_call_expr().is_some_and(|c| {
                    !c.arguments.args.is_empty() || c.arguments.find_keyword("condition").is_some()
                }) =>
            {
                AllowKind::Conditional
            }
            "pytest.mark.xfail" => AllowKind::Skip,
            _ => {
                if let Expr::List(items) = expr {
                    let mut params = false;
                    for item in &items.elts {
                        params |= self.mark(item);
                    }
                    return params;
                }
                return false;
            }
        };
        self.cases.skip(self.line(expr), kind, &name);
        false
    }

    fn function(&mut self, f: &StmtFunctionDef, mut params: bool) {
        if !f.name.starts_with("test")
            || f.decorator_list
                .iter()
                .any(|d| self.name(&d.expression) == "pytest.fixture")
        {
            return;
        }
        for d in &f.decorator_list {
            params |= self.mark(&d.expression);
        }
        let locals = calls::bindings(f);
        let shadowed = self
            .imports
            .keys()
            .filter(|name| f.parameters.find(name).is_some() || locals.contains(*name))
            .cloned()
            .collect::<Vec<_>>();
        let mut saved = Vec::new();
        for name in shadowed {
            saved.extend(self.imports.remove_entry(&name));
        }
        self.visit_body(&f.body);
        self.imports.extend(saved);
        if params {
            return;
        }
        let body = f
            .body
            .iter()
            .enumerate()
            .filter(|(i, s)| {
                !matches!(s, Stmt::Pass(_))
                    && !(*i == 0 && matches!(s,Stmt::Expr(e) if e.value.is_string_literal_expr()))
            })
            .map(|(_, s)| &self.source[s.range()])
            .collect::<Vec<_>>();
        if !body.is_empty() {
            let line = self.line(&f.name);
            self.cases.bodies.push(native::statement_body(
                line,
                f.name.start().to_usize() - self.starts[line - 1] + 1,
                f.name.to_string(),
                body,
            ));
        }
    }
}
