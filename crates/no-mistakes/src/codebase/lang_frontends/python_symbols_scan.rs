#[derive(Default)]
struct DeclarationScan {
    globals: BTreeSet<String>,
    nonlocals: BTreeSet<String>,
}

impl DeclarationScan {
    fn read(body: &[Stmt]) -> Self {
        let mut scan = Self::default();
        for stmt in body {
            scan.visit_stmt(stmt);
        }
        scan
    }
}

impl<'a> Visitor<'a> for DeclarationScan {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Global(global) => {
                self.globals
                    .extend(global.names.iter().map(|name| name.to_string()));
            }
            Stmt::Nonlocal(nonlocal) => {
                self.nonlocals
                    .extend(nonlocal.names.iter().map(|name| name.to_string()));
            }
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => {}
            _ => walk_stmt(self, stmt),
        }
    }
}

fn visit_function_header<'a, V>(visitor: &mut V, function: &'a StmtFunctionDef)
where
    V: Visitor<'a>,
{
    for decorator in &function.decorator_list {
        visitor.visit_expr(&decorator.expression);
    }
    if let Some(type_params) = &function.type_params {
        visitor.visit_type_params(type_params);
    }
    for parameter in function.parameters.iter_non_variadic_params() {
        if let Some(default) = parameter.default() {
            visitor.visit_expr(default);
        }
        if let Some(annotation) = parameter.annotation() {
            visitor.visit_expr(annotation);
        }
    }
    for parameter in [&function.parameters.vararg, &function.parameters.kwarg]
        .into_iter()
        .flatten()
    {
        if let Some(annotation) = parameter.annotation() {
            visitor.visit_expr(annotation);
        }
    }
    if let Some(returns) = &function.returns {
        visitor.visit_expr(returns);
    }
}
