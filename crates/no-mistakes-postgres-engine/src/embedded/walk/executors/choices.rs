//! Direct callable choices are separate from namespace and member receiver proof.
use super::{unwrap_ts_wrappers, BindingPattern, Expression, ScopeVisitor, VariableDeclarator};
use oxc_ast::ast::LogicalOperator;

use crate::embedded::receiver_types::Choice;

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn remember_executor_choice(
        &mut self,
        declaration: &VariableDeclarator<'_>,
    ) {
        if !self.member_query_proof.immutable_choice {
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
                    .cloned()
            }
            Expression::ConditionalExpression(branch) => self.join_executors(
                &branch.consequent,
                &branch.alternate,
                "unproven conditional consequent",
                "unproven conditional alternate",
            ),
            Expression::LogicalExpression(branch) if branch.operator != LogicalOperator::And => {
                self.join_executors(
                    &branch.left,
                    &branch.right,
                    "unproven fallback left operand",
                    "unproven fallback right operand",
                )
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
                let reason = "unproven optional executor property";
                let request = self
                    .parameter_path(member.object())
                    .and_then(|(start, mut path)| {
                        path.push(key.to_owned());
                        self.scoped.parameters.requirement(start, path)
                    });
                let Some(mut request) = request else {
                    return Some(Choice::known(Some(reason)));
                };
                let mut choice = Choice::known(None);
                request.reason = Some(reason);
                choice.reads.insert(chain.span.start, request);
                Some(choice)
            }
            _ => None,
        }
    }

    fn absent(&self, value: &Expression<'_>) -> bool {
        matches!(unwrap_ts_wrappers(value), Expression::NullLiteral(_))
            || matches!(unwrap_ts_wrappers(value), Expression::Identifier(id) if id.name == "undefined" && self.binding("undefined").is_none())
    }

    fn callable_arm(&self, value: &Expression<'_>) -> Option<Choice> {
        let value = unwrap_ts_wrappers(value);
        match value {
            Expression::AwaitExpression(awaited) => self.factory_call(&awaited.argument),
            Expression::CallExpression(_) => self.factory_call(value),
            _ if self.proven_executor(value) && !self.namespace_expression(value) => {
                Some(Choice::known(None))
            }
            // Relative owners are alternatives for a single binding. Do not
            // let one resolved owner prove every branch of a choice.
            _ if self.relative_executor_proof(value).is_some() => {
                Some(Choice::relative(self.relative_executor_owners(value)))
            }
            _ if self.executor_options.read_namespace_executors
                && super::super::resolve::provisional::is_proven_namespace_executor(
                    self, value,
                ) =>
            {
                Some(Choice::known(None))
            }
            _ => self.executor_choice(value),
        }
    }

    fn factory_call(&self, value: &Expression<'_>) -> Option<Choice> {
        let Expression::CallExpression(call) = unwrap_ts_wrappers(value) else {
            return None;
        };
        let Expression::Identifier(id) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        let name = id.name.as_str();
        let name = if let Some(factory) = self.functions.returned_factories.get(name) {
            if self.shadowed_locally(name) {
                return None;
            }
            factory.as_str()
        } else if self.binding(name).is_none() {
            name
        } else {
            return None;
        };
        if self.scoped.factories.contains(name) {
            return Some(Choice::known(None));
        }
        self.scoped
            .provisional_factories
            .get(name)
            .cloned()
            .map(Choice::relative)
    }

    fn join_executors(
        &self,
        left: &Expression<'_>,
        right: &Expression<'_>,
        left_gap: &'static str,
        right_gap: &'static str,
    ) -> Option<Choice> {
        let a = self.callable_arm(left);
        let b = self.callable_arm(right);
        // SQL text alone does not make a choice between two loggers an executor.
        if a.is_none() && b.is_none() {
            return None;
        }
        let mut result = Choice::default();
        for (arm, value, reason) in [(a, left, left_gap), (b, right, right_gap)] {
            if self.absent(value) {
                continue;
            }
            if arm.as_ref().is_none_or(|proof| proof.gap.is_some()) {
                result.gap.get_or_insert(reason);
            }
            if let Some(proof) = arm {
                result.evidence |= proof.evidence;
                for (offset, mut request) in proof.reads {
                    request.reason = Some(reason);
                    result.reads.insert(offset, request);
                }
                for owners in proof.groups.into_keys() {
                    result.groups.entry(owners).or_insert(reason);
                }
            }
        }
        Some(result)
    }
}
