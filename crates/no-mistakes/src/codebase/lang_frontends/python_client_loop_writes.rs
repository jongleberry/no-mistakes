#[derive(Default)]
struct Writes(BTreeSet<String>);

impl<'a> Visitor<'a> for Writes {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if !matches!(stmt, Stmt::FunctionDef(_) | Stmt::ClassDef(_)) {
            walk_stmt(self, stmt);
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        use ruff_python_ast::ExprContext::Load;
        if matches!(expr, Expr::Name(n) if n.ctx != Load)
            || matches!(expr, Expr::Attribute(a) if a.ctx != Load)
        {
            if let Some(key) = binding(expr) {
                self.0.insert(key);
            }
        }
        ruff_python_ast::visitor::walk_expr(self, expr);
    }
}

struct CarriedUrl {
    key: String,
    widened: String,
    original: String,
}

impl Reads<'_, '_> {
    fn uncertain_urls(&mut self, writes: &Writes, mut save: impl FnMut(CarriedUrl)) {
        for key in &writes.0 {
            if let Some(value) = self.imports.get_mut(key).filter(|s| formats::is_value(s)) {
                let arms = BTreeSet::from([Some(value.clone()), None]);
                let widened = self.clients.store(formats::Value::Choices(arms));
                let original = std::mem::replace(value, widened.clone());
                save(CarriedUrl {
                    key: key.clone(),
                    widened,
                    original,
                });
            }
        }
    }
}
