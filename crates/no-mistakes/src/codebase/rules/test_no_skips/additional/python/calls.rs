use super::{AllowKind, BTreeMap, Expr, Reader, Stmt, StmtFunctionDef, Visitor};
use ruff_python_ast::visitor::walk_stmt;

pub(super) fn module_hook(f: &StmtFunctionDef) -> bool {
    matches!(
        f.name.as_str(),
        "setUpModule"
            | "tearDownModule"
            | "setup_module"
            | "teardown_module"
            | "setup_function"
            | "teardown_function"
    )
}

pub(super) fn pytest_hook(f: &StmtFunctionDef) -> bool {
    matches!(
        f.name.as_str(),
        "setup_class" | "teardown_class" | "setup_method" | "teardown_method"
    )
}

// Hooks execute for the suite but are not independent test bodies.
pub(super) fn lifecycle(f: &StmtFunctionDef, asynchronous: bool) -> bool {
    matches!(
        f.name.as_str(),
        "setUp" | "tearDown" | "setUpClass" | "tearDownClass"
    ) || (asynchronous && matches!(f.name.as_str(), "asyncSetUp" | "asyncTearDown"))
}

impl Reader<'_> {
    pub(super) fn visit_calls(&mut self, f: &StmtFunctionDef, globals: &BTreeMap<String, String>) {
        let locals = bindings(f);
        let saved = std::mem::replace(&mut self.imports, globals.clone());
        self.imports
            .retain(|name, _| f.parameters.find(name).is_none() && !locals.contains(name));
        if self.unittest && f.parameters.find("self").is_some() {
            self.imports.insert("self".into(), "self".into());
        }
        self.in_function = true;
        self.visit_body(&f.body);
        self.in_function = false;
        self.imports = saved;
    }

    pub(super) fn record(&mut self, line: usize, name: &str) {
        let kind = if self.guarded {
            AllowKind::Conditional
        } else {
            AllowKind::Skip
        };
        self.cases.skip(line, kind, name);
    }
}

impl<'a> Visitor<'a> for Reader<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        self.bind(stmt);
        let saved = self.guarded;
        match stmt {
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) | Stmt::TypeAlias(_) => return,
            Stmt::If(branch) => {
                let entry = self.imports.clone();
                for arm in self.arms(branch) {
                    self.guarded = saved || arm.guarded;
                    if let Some(test) = arm.test {
                        self.visit_expr(test);
                    }
                    self.guarded |= arm.condition.is_none();
                    self.visit_body(arm.body);
                    self.imports.clone_from(&entry);
                }
                self.bind_global(stmt);
            }
            Stmt::Try(t) => {
                let entry = self.imports.clone();
                self.guarded = true;
                self.visit_body(&t.body);
                self.visit_body(&t.orelse);
                for handler in &t.handlers {
                    self.imports.clone_from(&entry);
                    self.visit_except_handler(handler);
                }
                self.guarded = saved;
                self.imports = entry;
                self.bind_try(t);
                self.visit_body(&t.finalbody);
            }
            Stmt::While(branch) => {
                self.visit_expr(&branch.test);
                let condition = self.truth(&branch.test);
                self.guarded |= condition.is_none();
                if condition != Some(false) {
                    self.visit_body(&branch.body);
                }
                if condition != Some(true) {
                    self.visit_body(&branch.orelse);
                }
            }
            Stmt::For(branch) => {
                self.visit_expr(&branch.iter);
                self.guarded = true;
                self.visit_body(&branch.body);
                self.visit_body(&branch.orelse);
            }
            Stmt::Match(branch) => {
                self.visit_expr(&branch.subject);
                self.guarded = true;
                for case in &branch.cases {
                    self.visit_match_case(case);
                }
            }
            _ => {
                if let Stmt::Raise(raise) = stmt {
                    if raise
                        .exc
                        .as_deref()
                        .is_some_and(|exc| self.name(exc) == "unittest.SkipTest")
                    {
                        self.record(self.line(stmt), "unittest.SkipTest");
                    }
                }
                walk_stmt(self, stmt);
            }
        }
        self.guarded = saved;
    }

    fn visit_annotation(&mut self, _: &'a Expr) {}

    fn visit_expr(&mut self, expr: &'a Expr) {
        self.executed(expr);
    }

    fn visit_comprehension(&mut self, generator: &'a ruff_python_ast::Comprehension) {
        self.visit_expr(&generator.iter);
        self.guarded = true;
        self.unbind(&generator.target);
        for condition in &generator.ifs {
            self.visit_expr(condition);
        }
    }
}

fn bindings(f: &StmtFunctionDef) -> std::collections::BTreeSet<String> {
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
        fn visit_comprehension(&mut self, generator: &'a ruff_python_ast::Comprehension) {
            // A comprehension's target belongs to its own scope.
            self.visit_expr(&generator.iter);
            for condition in &generator.ifs {
                self.visit_expr(condition);
            }
        }
        fn visit_expr(&mut self, expr: &'a Expr) {
            if matches!(expr, Expr::Lambda(_)) {
                return;
            }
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
