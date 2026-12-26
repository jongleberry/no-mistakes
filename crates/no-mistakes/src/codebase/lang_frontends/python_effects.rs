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
    postponed: bool,
    class: bool,
    outer_calls: BTreeSet<String>,
    arguments: BTreeMap<String, Vec<&'a ruff_python_ast::Arguments>>,
    skip_body: bool,
    eager: Vec<EffectBody<'a>>,
    nested: BTreeMap<String, Vec<EffectBody<'a>>>,
    aliases: BTreeMap<String, BTreeSet<String>>,
    globals: BTreeSet<String>,
    writes: BTreeSet<String>,
    calls: BTreeSet<String>,
}

include!("python_effect_bindings.rs");

impl<'a> Visitor<'a> for BodyEffects<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Global(global) => self
                .globals
                .extend(global.names.iter().map(ToString::to_string)),
            Stmt::Assign(assign) => {
                for target in &assign.targets {
                    self.assignment(target, &assign.value);
                }
            }
            // Local variable annotations are never evaluated, even when
            // function signatures and class annotations are eager.
            Stmt::AnnAssign(assign) => {
                if self.class {
                    self.visit_annotation(&assign.annotation);
                }
                if let Some(value) = &assign.value {
                    self.assignment(&assign.target, value);
                    self.visit_expr(value);
                }
                self.visit_expr(&assign.target);
                return;
            }
            Stmt::FunctionDef(f) => {
                self.skip_body = true;
                walk_stmt(self, stmt);
                self.writes.insert(f.name.to_string());
                self.nested
                    .entry(f.name.to_string())
                    .or_default()
                    .push(EffectBody::Function(f));
                return;
            }
            Stmt::ClassDef(c) => {
                self.skip_body = true;
                walk_stmt(self, stmt);
                self.writes.insert(c.name.to_string());
                self.eager.push(EffectBody::Class(c));
                self.nested
                    .entry(c.name.to_string())
                    .or_default()
                    .push(EffectBody::Constructor(c));
                return;
            }
            _ => {}
        }
        walk_stmt(self, stmt);
    }

    // Let Ruff walk decorators, defaults, bases and eager annotations in
    // the enclosing scope. Schedule the definition body separately.
    fn visit_body(&mut self, body: &'a [Stmt]) {
        if !std::mem::take(&mut self.skip_body) {
            ruff_python_ast::visitor::walk_body(self, body);
        }
    }

    fn visit_annotation(&mut self, expr: &'a Expr) {
        if !self.postponed {
            self.visit_expr(expr);
        }
    }

    fn visit_decorator(&mut self, decorator: &'a ruff_python_ast::Decorator) {
        // Applying @name calls the decorator when the definition is made.
        if let Expr::Name(name) = &decorator.expression {
            self.record_call(name.id.as_str());
        }
        self.visit_expr(&decorator.expression);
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
            Expr::Named(named) => self.assignment(&named.target, &named.value),
            Expr::Lambda(lambda) => {
                if let Some(params) = &lambda.parameters {
                    self.visit_parameters(params);
                }
                return;
            }
            Expr::ListComp(list) => return self.comprehension(&list.generators, [&*list.elt]),
            Expr::SetComp(set) => return self.comprehension(&set.generators, [&*set.elt]),
            Expr::DictComp(dict) => {
                let values = dict.key.as_deref().into_iter().chain([&*dict.value]);
                return self.comprehension(&dict.generators, values);
            }
            Expr::Generator(generator) => {
                self.visit_expr(&generator.generators[0].iter);
                return;
            }
            Expr::Call(call) => {
                if let Expr::Lambda(lambda) = &*call.func {
                    self.eager.push(EffectBody::Lambda(lambda));
                }
                if let Expr::Name(name) = &*call.func {
                    self.arguments
                        .entry(name.id.to_string())
                        .or_default()
                        .push(&call.arguments);
                    self.record_call(name.id.as_str());
                }
            }
            _ => {}
        }
        ruff_python_ast::visitor::walk_expr(self, expr);
    }
}

include!("python_reachable_calls.rs");
