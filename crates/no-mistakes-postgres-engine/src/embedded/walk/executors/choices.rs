//! Direct callable choices are separate from namespace and member receiver proof.
use super::{unwrap_ts_wrappers, BindingPattern, Expression, ScopeVisitor, VariableDeclarator};
use oxc_ast::ast::LogicalOperator;
use std::path::Path;

type Choice = Result<(), &'static str>;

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
                    .copied()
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
                if self.query_property_written(member.object()) {
                    return Some(Err("optional executor property was replaced"));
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

    fn callable_arm(&self, value: &Expression<'_>) -> Option<Choice> {
        let value = unwrap_ts_wrappers(value);
        match value {
            Expression::AwaitExpression(awaited) => self.factory_call(&awaited.argument),
            Expression::CallExpression(_) => self.factory_call(value),
            _ if self.proven_executor(value) && !self.namespace_expression(value) => Some(Ok(())),
            // Relative owners are alternatives for a single binding. Do not
            // let one resolved owner prove every branch of a choice.
            _ if self.relative_executor_proof(value).is_some() => {
                Some(Err("unresolved relative executor"))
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
        if self.binding(name).is_some() {
            return None;
        }
        if self.scoped.factories.contains(name) {
            return Some(Ok(()));
        }
        self.scoped
            .provisional_factories
            .contains_key(name)
            .then_some(Err("unresolved relative factory"))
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
        if a != Some(Ok(())) && !self.absent(left) {
            return Some(Err(left_gap));
        }
        if b != Some(Ok(())) && !self.absent(right) {
            return Some(Err(right_gap));
        }
        Some(Ok(()))
    }
}

impl ScopeVisitor<'_> {
    fn query_property_written(
        &self,
        receiver: &Expression<'_>,
    ) -> bool {
        self.member_origins(receiver).iter().any(|origin| {
            self.member_query_proof
                .escapes
                .get(origin)
                .is_some_and(|events| {
                    events
                        .iter()
                        .any(|event| event.kind == crate::embedded::walk::executors::namespace::EscapeKind::MemberWrite)
                })
        })
    }
}
