use super::{assignment::assignment_target_names, ClientHttpVisitor, ClientKind};
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentTarget, Expression, FunctionBody, Statement,
};

impl<'a> ClientHttpVisitor<'a> {
    pub(super) fn note_reassignment(&mut self, target: &AssignmentTarget<'_>) {
        for name in assignment_target_names(target) {
            if self.scopes.targets_module(&name) {
                self.reassigned.insert(name);
            }
        }
    }

    pub(super) fn finish_exports(&mut self) {
        // Resolve local factories after visiting declarations, including hoisted
        // functions. Imported factories are resolved by the export graph.
        for (result, callee, kind) in &self.results {
            if *kind != ClientKind::Client {
                continue;
            }
            if let Some((_, _, certain)) = self
                .exports
                .iter()
                .find(|(name, kind, _)| name == callee && *kind == ClientKind::Factory)
            {
                self.exports.push((
                    result.clone(),
                    ClientKind::Client,
                    *certain && !self.reassigned.contains(callee),
                ));
            }
        }
        for (name, kind, _) in &mut self.exports {
            if self.reassigned.contains(name) {
                *kind = ClientKind::Uncertain;
            }
        }
        self.results
            .retain(|(name, _, _)| !self.reassigned.contains(name));
        // A route can call its own factory. Resolve the returned import at
        // the call site even when the function itself is not exported.
        for (_, name, kind) in &mut self.pending {
            if *kind != ClientKind::Factory {
                continue;
            }
            if let Some((_, returned, result)) =
                self.results.iter().find(|(local, _, _)| local == name)
            {
                *kind = match result {
                    ClientKind::Factory => ClientKind::Client,
                    ClientKind::Uncertain => ClientKind::Uncertain,
                    _ => continue,
                };
                name.clone_from(returned);
            }
        }
    }

    pub(super) fn register_factory(&mut self, name: &str, start: u32) {
        self.factory_bodies
            .entry(start)
            .or_default()
            .push(name.into());
    }

    // Evaluate the return while the ordinary visitor still owns the body's
    // lexical bindings. Nested functions get their own creation evidence.
    // Visiting a closure does not prove it ran. An outer binding may keep its value.
    pub(super) fn walk_factory_body(&mut self, body: &FunctionBody<'a>) {
        let outer = std::mem::take(&mut self.created_client);
        let enclosing = self.scopes.results();
        oxc_ast_visit::walk::walk_function_body(self, body);
        self.scopes.join_results(enclosing);
        let created = std::mem::replace(&mut self.created_client, outer);
        let Some(names) = self.factory_bodies.remove(&body.span.start) else {
            return;
        };
        let (value, straight_line) = match body.statements.split_last() {
            Some((Statement::ReturnStatement(ret), setup)) => (
                ret.argument.as_ref(),
                setup.iter().all(|statement| {
                    matches!(
                        statement,
                        Statement::VariableDeclaration(_) | Statement::ExpressionStatement(_)
                    )
                }),
            ),
            _ => (None, false),
        };
        self.factory_return(names, value, straight_line, created);
    }

    pub(super) fn walk_arrow(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let outer = std::mem::take(&mut self.created_client);
        let enclosing = self.scopes.results();
        oxc_ast_visit::walk::walk_arrow_function_expression(self, arrow);
        self.scopes.join_results(enclosing);
        let created = std::mem::replace(&mut self.created_client, outer);
        if let Some(names) = self.factory_bodies.remove(&arrow.span.start) {
            self.factory_return(names, arrow.body.as_expression(), true, created);
        }
    }

    fn factory_return(
        &mut self,
        names: Vec<String>,
        value: Option<&Expression<'_>>,
        straight_line: bool,
        created: bool,
    ) {
        let result = value
            .and_then(|expr| self.client_value(expr))
            .map(|certain| certain && straight_line);
        if result.is_none() {
            let dependency = match value.map(Expression::get_inner_expression) {
                Some(Expression::Identifier(id)) => Some((
                    id.as_ref(),
                    if straight_line {
                        ClientKind::Factory
                    } else {
                        ClientKind::Uncertain
                    },
                )),
                Some(Expression::CallExpression(call)) if !created && straight_line => call
                    .callee
                    .get_inner_expression()
                    .get_identifier_reference()
                    .map(|id| (id, ClientKind::ForwardedFactory)),
                _ => None,
            };
            if let Some((id, kind)) = dependency {
                if !self.is_shadowed_name(&id.name) {
                    self.results.extend(
                        names
                            .into_iter()
                            .map(|name| (name, id.name.to_string(), kind)),
                    );
                    return;
                }
            }
        }
        if let Some(certain) = result.or(created.then_some(false)) {
            self.exports.extend(
                names
                    .into_iter()
                    .map(|name| (name, ClientKind::Factory, certain)),
            );
        }
    }
}
