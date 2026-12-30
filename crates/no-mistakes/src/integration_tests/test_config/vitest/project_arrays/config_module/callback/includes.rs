//! A changed include list can still name files outside the default test globs.
use super::{shared, unwrap_ts_wrappers, Expression, FunctionBody, Statement};
use crate::integration_tests::test_config::{shared_project_arrays::ExprMap, vitest::Options};

pub(super) fn retain_literals(
    body: &FunctionBody<'_>,
    bindings: &ExprMap<'_>,
    options: &mut Options,
    source: &str,
) {
    for list in &options.include_sources {
        let patterns = options.include.get_or_insert_default();
        for name in &list.names {
            if let Some(Expression::ArrayExpression(array)) =
                bindings.get(name).map(|v| unwrap_ts_wrappers(v))
            {
                for item in &array.elements {
                    if let Some(pattern) = item
                        .as_expression()
                        .and_then(|v| shared::optional_string(v, source))
                    {
                        patterns.push(pattern);
                    }
                }
            }
        }
        extend_includes(&body.statements, &list.names, patterns, source);
    }
}

/// Both callbacks and the module that exports a list can add literal patterns.
pub(in super::super::super) fn extend_includes(
    statements: &[Statement<'_>],
    names: &std::collections::BTreeSet<String>,
    patterns: &mut Vec<String>,
    source: &str,
) {
    for statement in statements {
        let Statement::ExpressionStatement(statement) = statement else {
            continue;
        };
        let Expression::CallExpression(call) = &statement.expression else {
            continue;
        };
        let Expression::StaticMemberExpression(member) = &call.callee else {
            continue;
        };
        let Expression::Identifier(id) = &member.object else {
            continue;
        };
        if names.contains(id.name.as_str())
            && matches!(member.property.name.as_str(), "push" | "unshift")
        {
            patterns.extend(
                call.arguments
                    .iter()
                    .filter_map(|arg| shared::optional_string(arg.as_expression()?, source)),
            );
        }
    }
}
