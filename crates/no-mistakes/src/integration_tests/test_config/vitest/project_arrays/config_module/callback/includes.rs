//! A changed include list can still name files outside the default test globs.
use super::{shared, unwrap_ts_wrappers, Expression, FunctionBody, Statement};
use crate::integration_tests::test_config::{shared_project_arrays::ExprMap, vitest::Options};
use oxc_ast::ast::{ArrowFunctionExpression, CallExpression, Function};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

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
        extend_literals(&body.statements, &list.names, patterns, source);
    }
}

/// Both callbacks and the module that exports a list can add literal strings.
pub(in super::super::super) fn extend_literals(
    statements: &[Statement<'_>],
    names: &std::collections::BTreeSet<String>,
    patterns: &mut Vec<String>,
    source: &str,
) {
    for_each_addition(statements, names, &mut |value| {
        patterns.extend(shared::optional_string(value, source));
    });
}

pub(in super::super::super) fn for_each_addition(
    statements: &[Statement<'_>],
    names: &std::collections::BTreeSet<String>,
    add: &mut dyn FnMut(&Expression<'_>),
) {
    let mut additions = Additions { names, add };
    for statement in statements {
        additions.visit_statement(statement);
    }
}

struct Additions<'s> {
    names: &'s std::collections::BTreeSet<String>,
    add: &'s mut dyn FnMut(&Expression<'_>),
}

// A push can be conditional or part of an initializer. A nested function
// has its own bindings and does not run when it is declared.
impl<'a> Visit<'a> for Additions<'_> {
    fn visit_function(&mut self, _function: &Function<'a>, _flags: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _arrow: &ArrowFunctionExpression<'a>) {}

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        walk::walk_call_expression(self, call);
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return;
        };
        let Expression::Identifier(id) = &member.object else {
            return;
        };
        if self.names.contains(id.name.as_str())
            && matches!(member.property.name.as_str(), "push" | "unshift")
        {
            for argument in &call.arguments {
                if let Some(value) = argument.as_expression() {
                    (self.add)(value);
                }
            }
        }
    }
}
