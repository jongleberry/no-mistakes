// Avoid expanding deferred calls in files with no global declarations.
fn has_globals(tree: &ModModule) -> bool {
    struct Globals(bool);
    impl<'a> Visitor<'a> for Globals {
        fn visit_stmt(&mut self, stmt: &'a Stmt) {
            self.0 |= matches!(stmt, Stmt::Global(_));
            if !self.0 {
                walk_stmt(self, stmt);
            }
        }
    }
    let mut globals = Globals(false);
    globals.visit_body(&tree.body);
    globals.0
}

// Cache syntax only. Bind direct callees at the call site, since a branch
// or a later definition can change which helpers are still visible.
#[derive(Default)]
struct CallEffects {
    globals: BTreeSet<String>,
    writes: BTreeSet<String>,
    calls: BTreeSet<String>,
}

impl<'a> Visitor<'a> for CallEffects {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Global(global) => self
                .globals
                .extend(global.names.iter().map(ToString::to_string)),
            Stmt::FunctionDef(f) => {
                self.writes.insert(f.name.to_string());
                self.visit_parameters(&f.parameters);
                for decorator in &f.decorator_list {
                    self.visit_decorator(decorator);
                }
                return;
            }
            Stmt::ClassDef(c) => {
                self.writes.insert(c.name.to_string());
            }
            _ => {}
        }
        walk_stmt(self, stmt);
    }

    fn visit_alias(&mut self, alias: &'a ruff_python_ast::Alias) {
        let name = alias.name.as_str();
        let local = alias.asname.as_ref().map_or_else(
            || name.split('.').next().unwrap_or(name),
            |alias| alias.as_str(),
        );
        self.writes.insert(local.to_owned());
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Name(name) if !name.ctx.is_load() => {
                self.writes.insert(name.id.to_string());
            }
            Expr::Call(call) => {
                if let Expr::Name(name) = &*call.func {
                    self.calls.insert(name.id.to_string());
                }
            }
            _ => {}
        }
        ruff_python_ast::visitor::walk_expr(self, expr);
    }
}

impl Reader<'_> {
    // Follow the same module functions as direct_call, without spending
    // more call budget or growing the native stack on recursive helpers.
    fn invalidate_globals(&mut self, mut pending: Vec<usize>) -> bool {
        let mut seen = BTreeSet::new();
        let mut changed = false;
        while let Some(position) = pending.pop() {
            if !self.has_globals || !seen.insert(position) {
                continue;
            }
            let function = self.definitions[&position];
            let effects = self.effects.entry(position).or_insert_with(|| {
                let mut effects = CallEffects::default();
                effects.visit_body(&function.body);
                effects
            });
            for call in &effects.calls {
                pending.extend(self.file.functions.get(call));
                pending.extend(self.possible.get(call).into_iter().flatten());
            }
            let scope = self.scopes.last_mut().expect("call scope");
            for name in effects.globals.intersection(&effects.writes) {
                scope.global_writes.insert(name.clone(), None);
                scope.global_imports.remove(name);
                scope.uncertain_globals.insert(name.clone());
                changed = true;
            }
        }
        changed
    }
}
