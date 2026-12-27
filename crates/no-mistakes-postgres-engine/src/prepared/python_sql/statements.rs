use super::{names, Collector, Scope};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Expr, Pattern, Stmt, WithItem};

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
        let mut deferred = Vec::new();
        self.block(body, names, None, &mut deferred);
        // A function can run after its enclosing block has rebound an import.
        // Keep only proofs that survive unchanged through the block.
        for (function, mut local) in deferred {
            local.retain(|name, proof| names.get(name) == Some(proof));
            for param in function.parameters.as_ref() {
                local.remove(param.name().as_str());
            }
            self.statements(&function.body, &mut local);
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
                Stmt::With(statement) if !statement.is_async => Some(names.clone()),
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
            visitor::walk_stmt(&mut walk, statement);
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
                self.collector
                    .block(body, &mut Scope::new(), Some(outer), self.deferred);
            }
            _ if self.incoming.is_some() => self.collector.statements(body, self.names),
            _ => self.collector.statements(body, &mut Scope::new()),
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
            _ => {
                self.names.clear();
                incoming.clear();
            }
        }
        if let Some(target) = &item.optional_vars {
            names::assign(self.names, target, binding);
        }
    }

    fn visit_match_case(&mut self, case: &'ast ruff_python_ast::MatchCase) {
        let saved = self.names.clone();
        visitor::walk_match_case(self, case);
        *self.names = saved;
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
            Stmt::Import(import) => names::import(self.names, &import.names, false, None),
            Stmt::ImportFrom(import) => names::import(
                self.names,
                &import.names,
                true,
                (import.level == 0)
                    .then(|| import.module.as_deref().and_then(names::module_driver))
                    .flatten(),
            ),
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
            Stmt::With(_) => match &self.incoming {
                Some(incoming) => self
                    .names
                    .retain(|name, proof| incoming.get(name) == Some(proof)),
                None => self.names.clear(),
            },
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
            Stmt::Assert(_) | Stmt::Expr(_) | Stmt::Pass(_) => {}
            _ => self.names.clear(),
        }
    }
}
