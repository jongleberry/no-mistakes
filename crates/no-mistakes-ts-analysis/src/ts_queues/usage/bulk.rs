//! The job names of an `addBulk` argument.

use oxc_ast::ast::{
    ArrayExpressionElement, ArrowFunctionBody, ArrowFunctionExpression, ChainElement, Class,
    Expression, Function, ObjectExpression, ObjectPropertyKind, ReturnStatement,
};
use oxc_ast_visit::Visit;
use oxc_syntax::scope::ScopeFlags;

/// The `name` of each job object of an array literal, or of the objects that
/// the callback of `<list>.map(callback)` can return. `None` is a name that is
/// not a string literal.
pub(super) fn bulk_job_names(argument: &Expression) -> Vec<Option<String>> {
    let mut names = Vec::new();
    if let Expression::ArrayExpression(jobs) = argument {
        for element in &jobs.elements {
            if let ArrayExpressionElement::ObjectExpression(job) = element {
                names.extend(object_job_names(job));
            }
        }
    } else {
        push_mapped_names(argument, &mut names);
    }
    names
}

fn object_job_names<'b>(
    job: &'b ObjectExpression<'_>,
) -> impl Iterator<Item = Option<String>> + 'b {
    job.properties.iter().filter_map(|property| match property {
        ObjectPropertyKind::ObjectProperty(property)
            if no_mistakes_ts_facts::ast::property_key_name(&property.key).as_deref()
                == Some("name") =>
        {
            Some(super::literal_str_expr(&property.value))
        }
        _ => None,
    })
}

fn push_mapped_names(argument: &Expression, names: &mut Vec<Option<String>>) {
    let call = match argument.get_inner_expression() {
        Expression::CallExpression(call) => call,
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::CallExpression(call) => call,
            _ => return,
        },
        _ => return,
    };
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return;
    };
    if member.property.name != "map" {
        return;
    }
    let callback = call
        .arguments
        .first()
        .and_then(|argument| argument.as_expression());
    match callback.map(Expression::get_inner_expression) {
        Some(Expression::ArrowFunctionExpression(arrow)) => match &arrow.body {
            ArrowFunctionBody::FunctionBody(body) => Returns(names).visit_function_body(body),
            body => {
                if let Some(returned) = body.as_expression() {
                    push_returned_names(returned, names);
                }
            }
        },
        Some(Expression::FunctionExpression(function)) => {
            if let Some(body) = &function.body {
                Returns(names).visit_function_body(body);
            }
        }
        _ => {}
    }
}

/// The names of the job objects that `returned` can be.
fn push_returned_names(returned: &Expression, names: &mut Vec<Option<String>>) {
    match returned.get_inner_expression() {
        Expression::ObjectExpression(job) => {
            for name in object_job_names(job) {
                // Several branches can build the same job.
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        Expression::ConditionalExpression(conditional) => {
            push_returned_names(&conditional.consequent, names);
            push_returned_names(&conditional.alternate, names);
        }
        _ => {}
    }
}

/// Reads what a function body returns itself, leaving out nested functions.
struct Returns<'n>(&'n mut Vec<Option<String>>);

impl<'a> Visit<'a> for Returns<'_> {
    fn visit_return_statement(&mut self, statement: &ReturnStatement<'a>) {
        if let Some(returned) = &statement.argument {
            push_returned_names(returned, self.0);
        }
    }

    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}

    // Methods are functions of their own.
    fn visit_class(&mut self, _: &Class<'a>) {}
}
