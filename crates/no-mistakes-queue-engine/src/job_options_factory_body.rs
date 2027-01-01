use super::super::extract_model::FactoryBodyDefaults;
use super::super::extract_visitor::QueueVisitor;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrowFunctionBody, Expression, FormalParameters, Function};
use oxc_ast_visit::Visit;

#[path = "job_options_factory_finder.rs"]
mod finder;
#[path = "job_options_factory_body_options.rs"]
mod options;
#[path = "job_options_factory_params.rs"]
mod params;
#[path = "job_options_factory_writes.rs"]
mod writes;
use finder::inspect_body;

pub(crate) fn note_factory_function<'a>(visitor: &mut QueueVisitor<'a>, func: &Function<'a>) {
    if !can_construct_queue(visitor) || !visitor.function_stack.is_empty() {
        return;
    }
    let (Some(id), Some(body)) = (&func.id, &func.body) else {
        return;
    };
    if let Some(defaults) = inspect_body(visitor, &id.name, &func.params, |f| {
        f.visit_function_body(body);
    }) {
        visitor
            .facts
            .factory_defaults
            .bodies
            .insert(id.name.to_string(), defaults);
    }
}

pub(crate) fn note_factory_default_function<'a>(
    visitor: &mut QueueVisitor<'a>,
    func: &Function<'a>,
) {
    if !can_construct_queue(visitor) || !visitor.function_stack.is_empty() {
        return;
    }
    let Some(body) = &func.body else {
        return;
    };
    if let Some(defaults) = inspect_body(visitor, "default", &func.params, |f| {
        f.visit_function_body(body);
    }) {
        if let Some(id) = &func.id {
            visitor
                .facts
                .factory_defaults
                .bodies
                .insert(id.name.to_string(), defaults.clone());
        }
        visitor
            .facts
            .factory_defaults
            .bodies
            .insert("default".to_string(), defaults);
    }
}

pub(crate) fn note_factory_variable<'a>(
    visitor: &mut QueueVisitor<'a>,
    name: &str,
    init: &Expression<'a>,
) {
    if !can_construct_queue(visitor) || !visitor.function_stack.is_empty() {
        return;
    }
    let defaults = match unwrap_ts_wrappers(init) {
        Expression::ArrowFunctionExpression(arrow) => {
            inspect_arrow_body(visitor, name, &arrow.params, &arrow.body)
        }
        Expression::FunctionExpression(func) => func.body.as_ref().and_then(|body| {
            inspect_body(visitor, name, &func.params, |f| f.visit_function_body(body))
        }),
        _ => None,
    };
    if let Some(defaults) = defaults {
        visitor
            .facts
            .factory_defaults
            .bodies
            .insert(name.to_string(), defaults);
    }
}

fn can_construct_queue(visitor: &QueueVisitor<'_>) -> bool {
    visitor.facts.has_queue_package_import
        || visitor
            .facts
            .imports
            .iter()
            .any(|i| i.source.starts_with('.'))
        || visitor.queue_require
        || !visitor.queue_classes.is_empty()
        || !visitor.namespace_imports.is_empty()
}

fn inspect_arrow_body<'a>(
    visitor: &mut QueueVisitor<'a>,
    name: &str,
    params: &FormalParameters<'a>,
    body: &ArrowFunctionBody<'a>,
) -> Option<FactoryBodyDefaults> {
    inspect_body(visitor, name, params, |finder| {
        if let Some(value) = body.as_expression() {
            finder.note_return(value);
        }
        finder.visit_arrow_function_body(body);
    })
}
