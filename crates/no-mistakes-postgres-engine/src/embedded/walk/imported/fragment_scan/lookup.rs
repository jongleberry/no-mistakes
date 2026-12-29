//! Data returned by a lookup is distinct from SQL executed inside it.
//! Use this only after checking the incoming values at the call site.
use super::{unwrap_ts_wrappers, Expression, FunctionBody, ReturnKind, ScopeVisitor, Statement};
use crate::embedded::tags::fragments::{holds_fragment, Read};
use oxc_ast::ast::{BindingPattern, FormalParameters, ObjectPropertyKind};

#[path = "lookup_inputs.rs"]
mod lookup_inputs;

pub(super) fn classify(
    visitor: &ScopeVisitor<'_>,
    body: &FunctionBody<'_>,
    params: &FormalParameters<'_>,
    records: &crate::fx::FxHashSet<&str>,
) -> ReturnKind {
    let Some((Statement::ReturnStatement(ret), prefix)) = body.statements.split_last() else {
        return ReturnKind::Unknown;
    };
    if !prefix
        .iter()
        .all(|s| matches!(s, Statement::VariableDeclaration(_)))
    {
        return ReturnKind::Unknown;
    }
    let Some(value) = &ret.argument else {
        return ReturnKind::Unknown;
    };
    let tags = visitor.functions.imported_sql_tags();
    let mut delegate = None;
    let mut inputs = Vec::new();
    let mut pending = vec![value];
    while let Some(expr) = pending.pop() {
        let expr = unwrap_ts_wrappers(expr);
        // A confirmed executor consumes the SQL. Its result cannot forward
        // the query fragment, even when returned without a local binding.
        if let Expression::CallExpression(call) = expr {
            if visitor
                .confirmed_executors
                .contains(&(call.span.start, call.span.end))
            {
                continue;
            }
        }
        if let Some(read) = Read::of(expr) {
            if let Some(plain) = tags.query_data(&read, &visitor.query_results) {
                if plain {
                    continue;
                }
                return ReturnKind::Unknown;
            }
        }
        if holds_fragment(expr, false, &mut |_| false, tags) {
            return ReturnKind::Unknown;
        }
        match expr {
            Expression::LogicalExpression(l) => pending.extend([&l.left, &l.right]),
            Expression::ConditionalExpression(c) => pending.extend([&c.consequent, &c.alternate]),
            Expression::ArrayExpression(array) => {
                for element in &array.elements {
                    let Some(value) = element.as_expression() else {
                        return ReturnKind::Unknown;
                    };
                    pending.push(value);
                }
            }
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    let ObjectPropertyKind::ObjectProperty(field) = property else {
                        return ReturnKind::Unknown;
                    };
                    pending.push(&field.value);
                }
            }
            Expression::CallExpression(call) => {
                if !lookup_call(visitor, call, prefix, &mut delegate, &mut inputs) {
                    return ReturnKind::Unknown;
                }
            }
            Expression::StaticMemberExpression(_)
                if prefix.is_empty() && plain_field(visitor, expr, params, records) => {}
            Expression::Identifier(id)
                if prefix.is_empty() && parameter(params, id.name.as_str()) => {}
            Expression::StringLiteral(_)
            | Expression::NullLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::NumericLiteral(_) => {}
            _ => return ReturnKind::Unknown,
        }
    }
    ReturnKind::Lookup { delegate, inputs }
}

// Only direct projections of checked parameters and one-level literal
// defaults are safe without a query result or an imported return summary.
fn plain_field(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
    params: &FormalParameters<'_>,
    records: &crate::fx::FxHashSet<&str>,
) -> bool {
    let Some(read) = Read::of(expr) else {
        return false;
    };
    let name = read.root.name.as_str();
    !read.called
        && !visitor
            .functions
            .imported_sql_tags()
            .reads_written_fragment(expr)
        && (parameter(params, name) || (read.path.len() == 1 && records.contains(name)))
}

fn lookup_call(
    visitor: &ScopeVisitor<'_>,
    call: &oxc_ast::ast::CallExpression<'_>,
    prefix: &[Statement<'_>],
    delegate: &mut Option<String>,
    inputs: &mut Vec<String>,
) -> bool {
    if !lookup_inputs::declarations(visitor, &call.callee, prefix, inputs) {
        return false;
    }
    for arg in &call.arguments {
        let Some(arg) = arg.as_expression() else {
            return false;
        };
        if !lookup_inputs::argument(visitor, arg, inputs) {
            return false;
        }
    }
    let callee = unwrap_ts_wrappers(&call.callee);
    match callee {
        Expression::Identifier(id)
            if visitor.imported_names.contains(id.name.as_str()) && delegate.is_none() =>
        {
            *delegate = Some(id.name.to_string());
        }
        Expression::StaticMemberExpression(method)
            if lookup_inputs::client_method(visitor, &method.object, prefix) => {}
        _ => return false,
    }
    true
}

fn parameter(params: &FormalParameters<'_>, name: &str) -> bool {
    params.items.iter().any(|p| {
        p.initializer.is_none()
            && matches!(&p.pattern, BindingPattern::BindingIdentifier(id) if id.name == name)
    })
}
