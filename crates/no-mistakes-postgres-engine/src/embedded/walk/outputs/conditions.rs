//! Keep branch evidence local to opt-in SQL outputs. The variant walk already
//! resolves shadowing, writes and negation before assigning its decision keys.
use super::{ast, unwrap_ts_wrappers, Expression, ScopeVisitor, Span};
use crate::embedded::placeholders::publish_placeholders;
use crate::executed_source::SqlOutputCondition;

pub(super) struct Parameter {
    owner: u32,
    declaration_start: u32,
    name: String,
    guards: Vec<Span>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Alternatives {
    pub by_text: [(String, SqlOutputCondition); 2],
}

impl super::State {
    pub(in crate::embedded::walk) fn note_boolean_parameter(
        &mut self,
        param: &ast::FormalParameter<'_>,
        id: &ast::BindingIdentifier<'_>,
        key: u64,
        owner: Option<u32>,
    ) {
        if param.optional
            || param.initializer.is_some()
            || !param
                .type_annotation
                .as_ref()
                .is_some_and(|ty| matches!(ty.type_annotation, ast::TSType::TSBooleanKeyword(_)))
        {
            return;
        }
        if let Some(owner) = owner {
            self.booleans.insert(
                key,
                Parameter {
                    owner,
                    declaration_start: id.span.start,
                    name: id.name.to_string(),
                    guards: Vec::new(),
                },
            );
        }
    }
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn note_output_guard(
        &mut self,
        statement: &ast::IfStatement<'_>,
        key: u64,
    ) {
        if self.outputs.is_none() {
            return;
        }
        let mut test = unwrap_ts_wrappers(&statement.test);
        if let Expression::UnaryExpression(unary) = test {
            if unary.operator != ast::UnaryOperator::LogicalNot {
                return;
            }
            test = unwrap_ts_wrappers(&unary.argument);
        }
        let Expression::Identifier(id) = test else {
            return;
        };
        if self.parameter_test_key(id.name.as_str()) != Some(key) {
            return;
        }
        let owner = self.output_function_scope();
        let Some(parameter) = self.outputs.as_mut().and_then(|s| s.booleans.get_mut(&key)) else {
            return;
        };
        if owner == Some(parameter.owner) {
            parameter.guards.push(statement.span);
        }
    }

    // Parameters are bound before enter_function. Its scope already exists
    // then, and stays distinct from block scopes and nested functions.
    fn output_function_scope(&self) -> Option<u32> {
        self.member_query_proof
            .scope_ids
            .get(*self.function_scopes.last()?)
            .copied()
    }

    pub(super) fn output_alternatives(&self, expr: &Expression<'_>) -> Option<Box<Alternatives>> {
        let Expression::Identifier(id) = unwrap_ts_wrappers(expr) else {
            return None;
        };
        let binding = self.binding(id.name.as_str())?;
        let [left, right] = binding.variants.as_deref()? else {
            return None;
        };
        let [(key, arm)] = left.choices.as_slice() else {
            return None;
        };
        if *arm > 1
            || right.choices != [(*key, 1 - arm)]
            || left.variants_truncated
            || right.variants_truncated
        {
            return None;
        }
        let parameter = self.outputs.as_ref()?.booleans.get(key)?;
        if self.output_function_scope() != Some(parameter.owner)
            || !left
                .append_sites
                .iter()
                .chain(&right.append_sites)
                .any(|site| {
                    parameter
                        .guards
                        .iter()
                        .any(|guard| guard.start < *site && *site < guard.end)
                })
        {
            return None;
        }
        let a = publish_placeholders(left.sql.clone());
        let b = publish_placeholders(right.sql.clone());
        // Equal public texts cannot distinguish paths, even at distinct sites.
        if a == b {
            return None;
        }
        let condition = |value| SqlOutputCondition {
            parameter: parameter.name.clone(),
            declaration_start: parameter.declaration_start,
            value,
        };
        Some(Box::new(Alternatives {
            by_text: [(a, condition(*arm == 0)), (b, condition(*arm == 1))],
        }))
    }
}
