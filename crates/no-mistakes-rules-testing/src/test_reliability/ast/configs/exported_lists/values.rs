use super::super::LocalFunction;
use super::{unwrap_ts_wrappers, Collector, ExportedProjectList, ExportedProjectLists, Runner};
use oxc_ast::ast::{ArrowFunctionExpression, Expression, Function, ObjectExpression, Statement};

/// A retries property alone also occurs on unrelated settings objects. Keep
/// semantic analysis scoped to Vitest test blocks and named runner projects.
pub(super) fn project_candidate(object: &ObjectExpression<'_>) -> bool {
    ["test", "name"]
        .iter()
        .any(|name| super::super::super::property(object, name).is_some())
}

pub(super) fn arrow_candidate(arrow: &ArrowFunctionExpression<'_>) -> bool {
    arrow.params.items.len() == 1
        && (arrow
            .get_expression()
            .is_some_and(|expr| matches!(unwrap_ts_wrappers(expr), Expression::Identifier(_)))
            || arrow.get_function_body().is_some_and(|body| {
                matches!(body.statements.as_slice(), [Statement::ReturnStatement(_)])
            }))
}

pub(super) fn candidate(f: &Function<'_>) -> bool {
    f.params.items.len() == 1
        && f.body.as_ref().is_some_and(|body| {
            matches!(body.statements.as_slice(), [Statement::ReturnStatement(_)])
        })
}

pub(super) fn function<'a>(
    collector: &Collector<'_, 'a>,
    result: &mut ExportedProjectLists,
    name: &str,
    f: &'a Function<'a>,
) {
    if f.id
        .as_ref()
        .and_then(|id| id.symbol_id.get())
        .is_some_and(|id| collector.bindings.semantic.scoping().symbol_is_mutated(id))
    {
        return;
    }
    if identity(collector, LocalFunction::Function(f)) {
        result.identities.insert(name.to_owned());
    }
}

fn identity(collector: &Collector<'_, '_>, function: LocalFunction<'_>) -> bool {
    let (params, body, expression) = match function {
        LocalFunction::Function(f) if !f.r#async && !f.generator => {
            (&f.params, f.body.as_deref(), None)
        }
        LocalFunction::Arrow(a) if !a.r#async => {
            (&a.params, a.get_function_body(), a.get_expression())
        }
        _ => return false,
    };
    let [param] = params.items.as_slice() else {
        return false;
    };
    if params.rest.is_some() || param.initializer.is_some() {
        return false;
    }
    let Some(symbol) = param
        .pattern
        .get_binding_identifier()
        .and_then(|id| id.symbol_id.get())
    else {
        return false;
    };
    let returned = expression.or_else(|| match body?.statements.as_slice() {
        [Statement::ReturnStatement(ret)] => ret.argument.as_ref(),
        _ => None,
    });
    matches!(returned.map(unwrap_ts_wrappers), Some(Expression::Identifier(id)) if collector.bindings.symbol(id) == Some(symbol))
}

pub(super) fn record<'a>(
    collector: &mut Collector<'_, 'a>,
    result: &mut ExportedProjectLists,
    name: &str,
    expr: &'a Expression<'a>,
) -> bool {
    if let Some(f) = collector.local_function(expr) {
        if identity(collector, f) {
            result.identities.insert(name.to_owned());
        }
        return true;
    }
    if !matches!(
        unwrap_ts_wrappers(collector.resolve_const(expr)),
        Expression::ObjectExpression(object) if project_candidate(object)
    ) {
        return false;
    }
    collector.vitest_projects(vec![collector.configs(expr, Runner::Vitest)]);
    let vitest = std::mem::take(&mut collector.locations);
    collector.playwright_project_list(vec![collector.configs(expr, Runner::Playwright)]);
    let playwright = std::mem::take(&mut collector.locations);
    result
        .projects
        .insert(name.to_owned(), ExportedProjectList { vitest, playwright });
    true
}
