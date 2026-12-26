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

use ruff_python_ast::{Pattern, StmtFunctionDef};

fn pattern_capture(pattern: &Pattern) -> Option<&ruff_python_ast::Identifier> {
    match pattern {
        Pattern::MatchAs(p) => p.name.as_ref(),
        Pattern::MatchStar(p) => p.name.as_ref(),
        Pattern::MatchMapping(p) => p.find_rest(),
        _ => None,
    }
}

// Creating a coroutine or generator does not execute its body.
fn runs_body(function: &StmtFunctionDef) -> bool {
    !function.is_async
        && !ruff_python_ast::helpers::any_over_body(&function.body, |expr| {
            matches!(expr, Expr::Yield(_) | Expr::YieldFrom(_))
        })
}

// Cache syntax only. Bind direct callees at the call site, since a branch
// or a later definition can change which helpers are still visible.
#[derive(Default)]
struct CallEffects {
    writes: BTreeSet<String>,
    calls: BTreeSet<String>,
}

#[derive(Default)]
struct BodyEffects<'a> {
    nested: BTreeMap<String, Vec<&'a StmtFunctionDef>>,
    globals: BTreeSet<String>,
    writes: BTreeSet<String>,
    calls: BTreeSet<String>,
}

impl<'a> Visitor<'a> for BodyEffects<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Global(global) => self
                .globals
                .extend(global.names.iter().map(ToString::to_string)),
            Stmt::FunctionDef(f) => {
                self.writes.insert(f.name.to_string());
                self.nested.entry(f.name.to_string()).or_default().push(f);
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

    fn visit_pattern(&mut self, pattern: &'a Pattern) {
        if let Some(name) = pattern_capture(pattern) {
            self.writes.insert(name.to_string());
        }
        ruff_python_ast::visitor::walk_pattern(self, pattern);
    }

    fn visit_except_handler(&mut self, handler: &'a ruff_python_ast::ExceptHandler) {
        let ruff_python_ast::ExceptHandler::ExceptHandler(arm) = handler;
        if let Some(name) = &arm.name {
            self.writes.insert(name.to_string());
        }
        ruff_python_ast::visitor::walk_except_handler(self, handler);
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

// Nested helpers can call siblings and themselves. Resolve each call in its
// lexical scope before adding the remaining module calls to the summary.
fn summarize_calls(root: &StmtFunctionDef) -> CallEffects {
    let mut summary = CallEffects::default();
    let mut pending = vec![(root, None)];
    let mut seen = BTreeSet::new();
    let mut scopes = Vec::new();
    while let Some((function, parent)) = pending.pop() {
        if !seen.insert(function.start()) || !runs_body(function) {
            continue;
        }
        let mut body = BodyEffects::default();
        body.visit_body(&function.body);
        summary
            .writes
            .extend(body.globals.intersection(&body.writes).cloned());
        let current = scopes.len();
        scopes.push((body.nested, parent));
        for call in body.calls {
            let mut scope = Some(current);
            while let Some(index) = scope {
                let (helpers, outer) = &scopes[index];
                if let Some(targets) = helpers.get(&call) {
                    pending.extend(targets.iter().map(|&target| (target, Some(index))));
                    break;
                }
                scope = *outer;
            }
            if scope.is_none() {
                summary.calls.insert(call);
            }
        }
    }
    summary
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
            let effects = self
                .effects
                .entry(position)
                .or_insert_with(|| summarize_calls(function));
            for call in &effects.calls {
                pending.extend(self.file.functions.get(call));
                pending.extend(self.possible.get(call).into_iter().flatten());
            }
            let scope = self.scopes.last_mut().expect("call scope");
            for name in &effects.writes {
                scope.global_writes.insert(name.clone(), None);
                scope.global_imports.remove(name);
                scope.uncertain_globals.insert(name.clone());
                changed = true;
            }
        }
        changed
    }
}
