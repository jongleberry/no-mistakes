use super::TsFactPlan;
use crate::codebase::ts_source::module_facts;
use oxc_ast::ast::{Expression, Program, Statement};
use oxc_semantic::SemanticBuilderReturn;

// Only a top-level factory-free mock can use the adjacent manual implementation.
// Skip semantic work on other files and share the runner binding checks with calls.
pub(super) fn specifiers(
    program: &Program<'_>,
    plan: TsFactPlan,
    semantic: Option<&SemanticBuilderReturn<'_>>,
    bindings: Option<&module_facts::TypeScriptModuleFacts>,
) -> Vec<String> {
    if !plan.resources
        || !program.body.iter().any(|statement| {
            let Statement::ExpressionStatement(statement) = statement else {
                return false;
            };
            let Expression::CallExpression(call) = statement.expression.get_inner_expression()
            else {
                return false;
            };
            call.arguments.len() == 1
                && call
                    .callee
                    .get_inner_expression()
                    .as_member_expression()
                    .and_then(|member| member.static_property_name())
                    .and_then(|method| method.as_str())
                    == Some("mock")
        })
    {
        return Vec::new();
    }
    let extracted;
    let facts = match bindings {
        Some(facts) => facts,
        None => {
            extracted = match semantic {
                Some(built) => {
                    module_facts::extract_from_semantic(&built.semantic, &built.diagnostics, false)
                }
                None => module_facts::extract_with_arguments(program, false),
            };
            &extracted
        }
    };
    facts
        .module_mock_calls
        .iter()
        .filter(|call| call.full && call.automock)
        .filter_map(|call| call.specifier.clone())
        .collect()
}
