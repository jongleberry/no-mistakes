use super::{native, AllowKind, Cases};
use ruff_python_ast::visitor::Visitor;
mod calls;
mod expressions;
mod imports;
mod tokens;
use ruff_python_ast::{Expr, ModModule, Stmt, StmtFunctionDef};
use ruff_text_size::Ranged;
use std::collections::BTreeMap;

struct Reader<'a> {
    source: &'a str,
    tokens: tokens::Tokens,
    starts: Vec<usize>,
    imports: BTreeMap<String, String>,
    cases: Cases,
    guarded: bool,
    unittest: bool,
    in_function: bool,
}

pub(super) fn collect(module: &ModModule, source: &str) -> Cases {
    if imports::excluded(&module.body) {
        return Cases::default();
    }
    let mut reader = Reader {
        source,
        tokens: tokens::Tokens::new(source),
        starts: std::iter::once(0)
            .chain(source.match_indices('\n').map(|(i, _)| i + 1))
            .collect(),
        imports: BTreeMap::new(),
        cases: Cases::default(),
        guarded: false,
        unittest: false,
        in_function: false,
    };
    // A module mark also applies to tests defined before the assignment.
    let mark = imports::last_mark(&module.body);
    let mut parametrized = false;
    for stmt in &module.body {
        if let Some((_, expr)) = mark.filter(|(s, _)| std::ptr::eq(*s, stmt)) {
            parametrized = reader.mark(expr);
        }
        reader.bind_global(stmt);
    }
    let globals = std::mem::take(&mut reader.imports);
    for stmt in &module.body {
        match stmt {
            Stmt::FunctionDef(f) => reader.function(f, parametrized, &globals, None),
            Stmt::ClassDef(class) => {
                let base = reader.base(class.bases());
                let start = reader.cases.checkpoint();
                reader.unittest = base != Some(false);
                let pytest = class.name.starts_with("Test") && !class.body.iter().any(|stmt| {
                    matches!(stmt, Stmt::FunctionDef(f) if matches!(f.name.as_str(), "__init__" | "__new__"))
                });
                if (reader.unittest || pytest) && !imports::excluded(&class.body) {
                    let mut params = parametrized;
                    for d in &class.decorator_list {
                        params |= reader.mark(&d.expression);
                    }
                    if let Some((_, expr)) = imports::last_mark(&class.body) {
                        params |= reader.mark(expr);
                    }
                    let hooks = reader.unittest && class.body.iter().any(|stmt| {
                        matches!(stmt, Stmt::FunctionDef(f) if f.name.starts_with("test"))
                    });
                    for item in &class.body {
                        if let Stmt::FunctionDef(f) = item {
                            if hooks && calls::lifecycle(f) {
                                reader.visit_calls(f, &globals);
                            } else {
                                reader.function(f, params, &globals, Some(class.start().to_u32()));
                            }
                        }
                    }
                }
                if base.is_none() {
                    reader.cases.uncertain(start);
                }
                reader.unittest = false;
                reader.imports.insert(
                    class.name.to_string(),
                    match base {
                        Some(true) => "unittest.TestCase",
                        Some(false) => "<local>",
                        None => "<unknown>",
                    }
                    .into(),
                );
                continue;
            }
            Stmt::Try(_) | Stmt::If(_) => {
                let saved = reader.imports.clone();
                reader.visit_stmt(stmt);
                reader.imports = saved;
                reader.bind_global(stmt);
            }
            _ => {
                reader.visit_stmt(stmt);
                continue;
            }
        }
        reader.bind(stmt);
    }
    reader.cases
}

impl Reader<'_> {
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

    fn function(
        &mut self,
        f: &StmtFunctionDef,
        mut params: bool,
        globals: &BTreeMap<String, String>,
        suite: Option<u32>,
    ) {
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
        self.visit_calls(f, globals);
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
            .map(|(_, s)| self.tokens.statement(s, self.source))
            .collect::<Vec<_>>();
        if !body.is_empty() {
            let line = self.line(&f.name);
            self.cases.bodies.push(native::statement_body(
                line,
                f.name.start().to_usize() - self.starts[line - 1] + 1,
                f.name.to_string(),
                body,
                suite,
            ));
        }
    }
}
