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
        self.executor_choice_with_absent(expression, false)
    }

    fn executor_choice_with_absent(
        &self,
        expression: &Expression<'_>,
        absent_ok: bool,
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
                absent_ok || self.choice_guard_covers(&branch.test, &branch.consequent, true),
                absent_ok || self.choice_guard_covers(&branch.test, &branch.alternate, false),
            ),
            Expression::LogicalExpression(branch) if branch.operator != LogicalOperator::And => {
                self.join_executors(
                    &branch.left,
                    &branch.right,
                    "unproven fallback left operand",
                    "unproven fallback right operand",
                    true,
                    absent_ok,
                )
            }
            Expression::ChainExpression(chain) => {
                let member = chain.expression.member_expression()?;
                self.executor_property_choice(
                    member.object(),
                    member.static_property_name()?.as_str()?,
                    chain.span.start,
                    "unproven optional executor property",
                    absent_ok,
                )
            }
            _ => None,
        }
    }

    fn executor_property_choice(
        &self,
        object: &Expression<'_>,
        key: &str,
        offset: u32,
        reason: &'static str,
        absent_ok: bool,
    ) -> Option<Choice> {
        let (start, mut path) = self.parameter_path(object)?;
        path.push(key.to_owned());
        let configured = self.executor_options.selects_executor_name(key);
        let Some(mut request) = self.scoped.parameters.requirement(start, path) else {
            return Some(Choice {
                evidence: configured,
                gap: Some(reason),
                ..Choice::default()
            });
        };
        request.absent_ok = absent_ok;
        request.configured_executor_key = configured;
        let mut choice = Choice::known(None);
        choice.evidence = configured;
        request.reason = Some(reason);
        choice.reads.insert((offset, None), request);
        Some(choice)
    }

    fn absent(&self, value: &Expression<'_>) -> bool {
        matches!(unwrap_ts_wrappers(value), Expression::NullLiteral(_))
            || matches!(unwrap_ts_wrappers(value), Expression::Identifier(id) if id.name == "undefined" && self.binding("undefined").is_none())
    }

    fn callable_arm(&self, value: &Expression<'_>, absent_ok: bool) -> Option<Choice> {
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
            expression @ (Expression::StaticMemberExpression(_)
            | Expression::ComputedMemberExpression(_)) => {
                let member = expression.as_member_expression()?;
                if member.optional() {
                    return None;
                }
                self.executor_property_choice(
                    member.object(),
                    member.static_property_name()?.as_str()?,
                    oxc_span::GetSpan::span(expression).start,
                    "unproven executor property",
                    absent_ok,
                )
            }
            _ => self.executor_choice_with_absent(value, absent_ok),
        }
    }

    fn join_executors(
        &self,
        left: &Expression<'_>,
        right: &Expression<'_>,
        left_gap: &'static str,
        right_gap: &'static str,
        left_absent_ok: bool,
        right_absent_ok: bool,
    ) -> Option<Choice> {
        let left_present = self.present_choice_arm(left);
        let right_present = self.present_choice_arm(right);
        let a = self.callable_arm(left, left_absent_ok || right_present);
        let b = self.callable_arm(right, right_absent_ok || left_present);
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
