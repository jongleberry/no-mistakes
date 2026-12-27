mod branches;
mod writes;
use super::{names, Collector, Scope};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Expr, Pattern, Stmt, WithItem};
use writes::Writes;

type Deferred<'a> = Vec<(&'a ruff_python_ast::StmtFunctionDef, Scope)>;

struct BindingVisitor<'walk, 'source, 'ast> {
    collector: &'walk mut Collector<'source>,
    names: &'walk mut Scope,
    incoming: Option<Scope>,
    deferred: &'walk mut Deferred<'ast>,
    class_outer: Option<&'walk Scope>,
    statement: &'ast Stmt,
}

impl Collector<'_> {
    pub(super) fn statements(&mut self, body: &[Stmt], names: &mut Scope) {
        self.scope(body, names, None, &Writes::collect(body));
    }

    fn scope(
        &mut self,
        body: &[Stmt],
        names: &mut Scope,
        module: Option<&Scope>,
        writes: &Writes<'_>,
    ) {
        let mut deferred = Vec::new();
        self.block(body, names, None, &mut deferred);
        let globals = module
            .filter(|_| !deferred.is_empty())
            .cloned()
            .map(|mut names| {
                writes.nested_globals(&mut names);
                names
            });
        for (function, mut local) in deferred {
            let module_position = module.is_none().then(|| function.range.start().to_u32());
            writes.inherit(&mut local, names, module_position);
            let globals = globals.as_ref().unwrap_or(&local);
            let mut inner = local.clone();
            let nested = Writes::collect(&function.body);
            nested.exclude_locals(&mut inner, globals);
            for param in function.parameters.as_ref() {
                inner.remove(param.name().as_str());
            }
            self.scope(&function.body, &mut inner, Some(globals), &nested);
        }
    }

    fn block<'a>(
        &mut self,
        body: &'a [Stmt],
        names: &mut Scope,
        class_outer: Option<&Scope>,
        deferred: &mut Deferred<'a>,
    ) {
        for statement in body {
            let incoming = match statement {
                Stmt::With(_) => Some(names.clone()),
                _ => None,
            };
            let mut walk = BindingVisitor {
                deferred,
                class_outer,
                statement,
                collector: self,
                names,
                incoming,
            };
            walk.walk(statement);
            walk.finish(statement);
        }
    }
}

impl<'ast> Visitor<'ast> for BindingVisitor<'_, '_, 'ast> {
    fn visit_expr(&mut self, expr: &'ast Expr) {
        self.collector.expression(expr, self.names);
    }

    fn visit_body(&mut self, body: &'ast [Stmt]) {
        match self.statement {
            Stmt::FunctionDef(def) => {
                let mut local = self.class_outer.unwrap_or(self.names).clone();
                names::retain_factories(&mut local);
                self.deferred.push((def, local));
            }
            // Methods close over the surrounding lexical scope, never class attributes.
            Stmt::ClassDef(_) => {
                let outer = self.class_outer.unwrap_or(self.names);
                let mut class = outer.clone();
                names::retain_factories(&mut class);
                self.collector
                    .block(body, &mut class, Some(outer), self.deferred);
            }
            Stmt::With(_) => {
                self.collector
                    .block(body, self.names, self.class_outer, self.deferred);
            }
            _ => {
                // A branch may never run. Its new bindings cannot escape, but
                // a possible replacement invalidates the old proof.
                let mut branch = self.names.clone();
                self.collector
                    .block(body, &mut branch, self.class_outer, self.deferred);
                self.names
                    .retain(|name, proof| branch.get(name) == Some(proof));
            }
        }
    }

    fn visit_with_item(&mut self, item: &'ast WithItem) {
        visitor::walk_with_item(self, item);
        let Some(incoming) = &mut self.incoming else {
            return;
        };
        let binding = names::resolve(&item.context_expr, self.names);
        match binding {
            Some(names::Binding::Transaction) => {}
            Some(names::Binding::Cursor(_)) if matches!(item.context_expr, Expr::Call(_)) => {}
            Some(names::Binding::Connection(_) | names::Binding::Cursor(_)) => {
                names::retain_factories(incoming);
            }
            _ => {}
        }
        if let Some(target) = &item.optional_vars {
            names::assign(self.names, target, binding);
        }
    }

    fn visit_except_handler(&mut self, handler: &'ast ruff_python_ast::ExceptHandler) {
        let ruff_python_ast::ExceptHandler::ExceptHandler(handler) = handler;
        if let Some(exception) = &handler.type_ {
            self.visit_expr(exception);
        }
        if let Some(name) = &handler.name {
            self.names.remove(name.as_str());
        }
        self.visit_body(&handler.body);
    }

    fn visit_pattern(&mut self, pattern: &'ast Pattern) {
        visitor::walk_pattern(self, pattern);
        if let Some(captured) = pattern.capture_name() {
            self.names.remove(captured.as_str());
        }
    }
}

impl BindingVisitor<'_, '_, '_> {
    fn finish(&mut self, statement: &Stmt) {
        match statement {
            Stmt::Import(_) | Stmt::ImportFrom(_) => names::import_statement(self.names, statement),
            Stmt::Assign(assign) => {
                let binding = names::resolve(&assign.value, self.names);
                for target in &assign.targets {
                    names::assign(self.names, target, binding);
                }
            }
            Stmt::AnnAssign(assign) => {
                if let Some(value) = &assign.value {
                    let binding = names::resolve(value, self.names);
                    names::assign(self.names, &assign.target, binding);
                }
            }
            Stmt::With(_) => {
                if let Some(incoming) = &self.incoming {
                    self.names
                        .retain(|name, proof| incoming.get(name) == Some(proof));
                }
            }
            Stmt::ClassDef(class) => {
                self.names.remove(class.name.as_str());
            }
            Stmt::FunctionDef(function) => {
                self.names.remove(function.name.as_str());
            }
            Stmt::AugAssign(assign) => names::hide_target(self.names, &assign.target),
            Stmt::Delete(delete) => {
                for target in &delete.targets {
                    names::hide_target(self.names, target);
                }
            }
            Stmt::TypeAlias(alias) => names::hide_target(self.names, &alias.name),
            _ => {}
        }
    }
}
