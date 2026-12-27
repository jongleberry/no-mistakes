use super::{native, AllowKind, Cases};
use ruff_python_ast::visitor::Visitor;
mod calls;
mod classes;
mod expressions;
mod imports;
mod lineage;
mod marks;
mod suite_marks;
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
    if imports::excluded(&module.body) == Some(true) {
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
    let parametrized = reader.suite_marks(&module.body);
    let globals = std::mem::take(&mut reader.imports);
    let mut classes = lineage::Classes::default();
    for stmt in &module.body {
        match stmt {
            Stmt::FunctionDef(f) if calls::module_hook(f) => reader.visit_calls(f, &globals),
            Stmt::FunctionDef(f) => reader.function(f, parametrized, &globals, None),
            Stmt::ClassDef(class) => {
                reader.class(class, &mut classes, parametrized, &globals, None);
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
    // Multiple selected subclasses can run the very same source declaration.
    let mut bodies = std::collections::BTreeSet::new();
    reader.cases.bodies.retain(|body| bodies.insert(body.line));
    let mut skips = std::collections::BTreeSet::new();
    reader
        .cases
        .skips
        .retain(|(line, _, message)| skips.insert((*line, message.clone())));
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
            params |= self.mark(&d.expression, false);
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
