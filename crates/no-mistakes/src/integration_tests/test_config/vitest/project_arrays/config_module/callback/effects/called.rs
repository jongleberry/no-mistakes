//! A call of a function in this file, such as `project('unit')`.
use super::{constants, Effects};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_ast_visit::Visit;

impl<'a> Effects<'a, '_, '_> {
    /// Looks for the changes in the body of the function that the call runs. Its
    /// arguments count as changed when the body changes anything. Returns `false` when
    /// the function is not found in this file.
    pub(super) fn visit_local_call(&mut self, call: &CallExpression<'a>) -> bool {
        let (name, member) = match unwrap_ts_wrappers(&call.callee) {
            Expression::Identifier(name) => (name.name.as_str(), false),
            Expression::StaticMemberExpression(method) => match &method.object {
                Expression::Identifier(name) => (name.name.as_str(), true),
                _ => return false,
            },
            _ => return false,
        };
        let changes = match self.called.get(name) {
            Some(changes) => *changes,
            None => match self.body_changes(name, member) {
                Some(changes) => changes,
                None => return false,
            },
        };
        for argument in &call.arguments {
            if changes {
                self.mentions.visit_argument(argument);
            } else {
                self.visit_argument(argument);
            }
        }
        true
    }

    fn body_changes(&mut self, name: &str, member: bool) -> Option<bool> {
        let ctx = self.mentions.ctx;
        let value = ctx.bindings.get(name).copied();
        let value = value.filter(|value| match unwrap_ts_wrappers(value) {
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => !member,
            Expression::ObjectExpression(_) => member,
            _ => false,
        });
        let body = ctx.functions.get(name).copied().filter(|_| !member);
        if value.is_none() && body.is_none() {
            return None;
        }
        // A function that calls itself is looked at once.
        self.called.insert(name.to_owned(), false);
        let outer = std::mem::take(&mut self.mentions.names);
        let initializer = std::mem::take(&mut self.initializer);
        if let Some(value) = value {
            self.visit_expression(value);
        } else if let Some(body) = body {
            self.visit_function_body(body);
        }
        self.initializer = initializer;
        let mut names = std::mem::replace(&mut self.mentions.names, outer);
        names.retain(|name| !constants::is_constant(name, ctx));
        let changes = !names.is_empty();
        self.called.insert(name.to_owned(), changes);
        self.mentions.names.extend(names);
        Some(changes)
    }
}
