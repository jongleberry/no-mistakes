//! Direct callable choices are separate from namespace and member receiver proof.
use super::{unwrap_ts_wrappers, BindingPattern, Expression, ScopeVisitor, VariableDeclarator};
use oxc_ast::ast::LogicalOperator;
use std::path::Path;

type Choice = Result<(), &'static str>;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn remember_executor_choice(
        &mut self,
        kind: oxc_ast::ast::VariableDeclarationKind,
        declaration: &VariableDeclarator<'_>,
    ) {
        if !matches!(
            kind,
            oxc_ast::ast::VariableDeclarationKind::Const
                | oxc_ast::ast::VariableDeclarationKind::Using
                | oxc_ast::ast::VariableDeclarationKind::AwaitUsing
        ) {
            return;
        }
        if let (BindingPattern::BindingIdentifier(id), Some(init)) =
            (&declaration.id, &declaration.init)
        {
            if let Some(choice) = self.executor_choice(init) {
                let scope = *self
                    .member_query_proof
                    .scope_ids
                    .last()
                    .expect("declaration scope");
                self.member_query_proof
                    .choices
                    .entry(scope)
                    .or_default()
                    .insert(id.name.to_string(), choice);
            }
        }
    }

    pub(in crate::embedded::walk) fn executor_choice(
        &self,
        expression: &Expression<'_>,
    ) -> Option<Choice> {
        if !self.executor_options.selects_executors() {
            return None;
        }
        match unwrap_ts_wrappers(expression) {
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                self.member_query_proof
                    .choices
                    .get(&self.capture_scope(name)?)?
                    .get(name)
                    .copied()
            }
            Expression::ConditionalExpression(branch) => Some(self.join_executors(
                &branch.consequent,
                &branch.alternate,
                "unproven conditional consequent",
                "unproven conditional alternate",
            )),
            Expression::LogicalExpression(branch) if branch.operator != LogicalOperator::And => {
                Some(self.join_executors(
                    &branch.left,
                    &branch.right,
                    "unproven fallback left operand",
                    "unproven fallback right operand",
                ))
            }
            Expression::ChainExpression(chain) => {
                let member = chain.expression.member_expression()?;
                let key = member.static_property_name()?.as_str()?;
                if !self
                    .executor_options
                    .executor_names
                    .iter()
                    .any(|name| name == key)
                {
                    return None;
                }
                let proven =
                    self.parameter_path(member.object())
                        .is_some_and(|(start, mut path)| {
                            path.push(key.to_owned());
                            let parameters = &self.scoped.parameters;
                            parameters.request(start, path).is_some_and(|request| {
                                request
                                    .prove(
                                        Path::new(""),
                                        &parameters.module,
                                        &|_, _, _| None,
                                        &|_| None,
                                    )
                                    .is_ok()
                            })
                        });
                Some(
                    proven
                        .then_some(())
                        .ok_or("unproven optional executor property"),
                )
            }
            _ => None,
        }
    }

    fn absent(&self, value: &Expression<'_>) -> bool {
        matches!(unwrap_ts_wrappers(value), Expression::NullLiteral(_))
            || matches!(unwrap_ts_wrappers(value), Expression::Identifier(id) if id.name == "undefined" && self.binding("undefined").is_none())
    }

    fn callable_arm(&self, value: &Expression<'_>) -> bool {
        let value = unwrap_ts_wrappers(value);
        match value {
            Expression::AwaitExpression(awaited) => self.factory_call(&awaited.argument),
            Expression::CallExpression(_) => self.factory_call(value),
            _ => {
                (self.proven_executor(value) && !self.namespace_expression(value))
                    || self.executor_choice(value) == Some(Ok(()))
            }
        }
    }

    fn factory_call(&self, value: &Expression<'_>) -> bool {
        let Expression::CallExpression(call) = unwrap_ts_wrappers(value) else {
            return false;
        };
        matches!(unwrap_ts_wrappers(&call.callee), Expression::Identifier(id)
            if self.scoped.factories.contains(id.name.as_str()) && self.binding(id.name.as_str()).is_none())
    }

    fn join_executors(
        &self,
        left: &Expression<'_>,
        right: &Expression<'_>,
        left_gap: &'static str,
        right_gap: &'static str,
    ) -> Choice {
        // A nullish arm cannot execute SQL. At least one arm still needs proof.
        if self.absent(left) {
            return self.callable_arm(right).then_some(()).ok_or(right_gap);
        }
        if !self.callable_arm(left) {
            return Err(left_gap);
        }
        (self.absent(right) || self.callable_arm(right))
            .then_some(())
            .ok_or(right_gap)
    }
}
