use super::{AllowKind, Expr, Reader, Stmt, Visitor};
use ruff_python_ast::visitor::walk_stmt;

fn self_skip(expr: &Expr) -> bool {
    let Expr::Attribute(attr) = expr else {
        return false;
    };
    attr.attr.as_str() == "skipTest" && attr.value.as_name_expr().is_some_and(|n| n.id == "self")
}

impl<'a> Visitor<'a> for Reader<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        self.bind(stmt);
        let skip = match stmt {
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => return,
            Stmt::Expr(e) => e.value.as_call_expr().and_then(|call| {
                if self.unittest && self_skip(&call.func) {
                    Some("self.skipTest")
                } else {
                    (self.name(&call.func) == "pytest.skip").then_some("pytest.skip")
                }
            }),
            Stmt::Raise(raise) if self.unittest => raise
                .exc
                .as_deref()
                .filter(|exc| self.name(exc) == "unittest.SkipTest")
                .map(|_| "unittest.SkipTest"),
            _ => None,
        };
        if let Some(name) = skip {
            let kind = if self.guarded {
                AllowKind::Conditional
            } else {
                AllowKind::Skip
            };
            self.cases.skip(self.line(stmt), kind, name);
        }
        let saved = self.guarded;
        self.guarded |= matches!(
            stmt,
            Stmt::If(_) | Stmt::Match(_) | Stmt::For(_) | Stmt::While(_)
        );
        walk_stmt(self, stmt);
        self.guarded = saved;
    }
}

pub(super) fn bindings(f: &super::StmtFunctionDef) -> std::collections::BTreeSet<String> {
    #[derive(Default)]
    struct Names(std::collections::BTreeSet<String>);
    impl<'a> Visitor<'a> for Names {
        fn visit_stmt(&mut self, stmt: &'a Stmt) {
            let imports = match stmt {
                Stmt::Import(i) => &i.names,
                Stmt::ImportFrom(i) => &i.names,
                Stmt::FunctionDef(_) | Stmt::ClassDef(_) => return,
                _ => return walk_stmt(self, stmt),
            };
            for a in imports {
                self.0
                    .insert(a.asname.as_ref().unwrap_or(&a.name).to_string());
            }
        }
        fn visit_expr(&mut self, expr: &'a Expr) {
            if let Expr::Name(n) = expr {
                if n.ctx == ruff_python_ast::ExprContext::Store {
                    self.0.insert(n.id.to_string());
                }
            } else {
                ruff_python_ast::visitor::walk_expr(self, expr);
            }
        }
    }
    let mut names = Names::default();
    names.visit_body(&f.body);
    names.0
}
