use super::{names, Collector, Scope};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Expr, Pattern, Stmt, WithItem};

struct BindingVisitor<'walk, 'source> {
    collector: &'walk mut Collector<'source>,
    names: &'walk mut Scope,
    incoming: Option<Scope>,
    function: Option<Scope>,
}

impl Collector<'_> {
    pub(super) fn statements(&mut self, body: &[Stmt], names: &mut Scope) {
        for statement in body {
            let incoming = match statement {
                Stmt::With(statement) if !statement.is_async => Some(names.clone()),
                _ => None,
            };
            // Imports can be shared with a function. A live connection or cursor
            // from the enclosing scope has no such lifetime guarantee.
            let function = if let Stmt::FunctionDef(def) = statement {
                let mut local = names.clone();
                names::retain_factories(&mut local);
                local.remove(def.name.as_str());
                for param in def.parameters.as_ref() {
                    local.remove(param.name().as_str());
                }
                Some(local)
            } else {
                None
            };
            let mut walk = BindingVisitor {
                function,
                collector: self,
                names,
                incoming,
            };
            visitor::walk_stmt(&mut walk, statement);
            walk.finish(statement);
        }
    }
}

impl<'ast> Visitor<'ast> for BindingVisitor<'_, '_> {
    fn visit_expr(&mut self, expr: &'ast Expr) {
        self.collector.expression(expr, self.names);
    }

    fn visit_body(&mut self, body: &'ast [Stmt]) {
        if let Some(local) = &mut self.function {
            self.collector.statements(body, local);
        } else if self.incoming.is_some() {
            self.collector.statements(body, self.names);
        } else {
            self.collector.statements(body, &mut Scope::new());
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

impl BindingVisitor<'_, '_> {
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
