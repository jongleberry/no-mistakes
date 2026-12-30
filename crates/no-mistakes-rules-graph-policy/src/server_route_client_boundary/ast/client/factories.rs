use super::{assignment::assignment_target_names, ClientHttpVisitor, ClientKind};
use oxc_ast::ast::{AssignmentTarget, FunctionBody, Statement};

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
        for (result, callee) in &self.results {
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
            .retain(|(name, _)| !self.reassigned.contains(name));
    }

    pub(super) fn register_factory(&mut self, name: &str, body: &FunctionBody<'_>) {
        self.factory_bodies
            .entry(body.span.start)
            .or_default()
            .push(name.into());
    }

    // Evaluate the return while the ordinary visitor still owns the body's
    // lexical bindings. Nested functions get their own creation evidence.
    pub(super) fn walk_factory_body(&mut self, body: &FunctionBody<'a>) {
        let outer = std::mem::take(&mut self.created_client);
        oxc_ast_visit::walk::walk_function_body(self, body);
        let created = std::mem::replace(&mut self.created_client, outer);
        let Some(names) = self.factory_bodies.remove(&body.span.start) else {
            return;
        };
        let result = match body.statements.split_last() {
            Some((Statement::ReturnStatement(ret), setup)) => {
                let straight_line = setup.iter().all(|statement| {
                    matches!(
                        statement,
                        Statement::VariableDeclaration(_) | Statement::ExpressionStatement(_)
                    )
                });
                ret.argument
                    .as_ref()
                    .and_then(|expr| self.client_value(expr))
                    .map(|certain| certain && straight_line)
            }
            _ => None,
        };
        if let Some(certain) = result.or(created.then_some(false)) {
            self.exports.extend(
                names
                    .into_iter()
                    .map(|name| (name, ClientKind::Factory, certain)),
            );
        }
    }
}
