use super::super::extract_model::{FactoryBodyDefaults, JobOptionEvidence, PassthroughKind};
use super::super::extract_visitor::QueueVisitor;
use super::defaults::queue_defaults_with_flag;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, ArrowFunctionBody, ArrowFunctionExpression, BindingPattern, Class, Expression,
    FormalParameters, Function, NewExpression,
};
use oxc_ast_visit::{walk, Visit};

#[path = "job_options_factory_body_options.rs"]
mod options;

pub(crate) fn note_factory_function<'a>(visitor: &mut QueueVisitor<'a>, func: &Function<'a>) {
    if !can_construct_queue(visitor) || !visitor.function_stack.is_empty() {
        return;
    }
    let (Some(id), Some(body)) = (&func.id, &func.body) else {
        return;
    };
    if let Some(defaults) = inspect_body(visitor, &func.params, |f| f.visit_function_body(body)) {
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
    if let Some(defaults) = inspect_body(visitor, &func.params, |f| f.visit_function_body(body)) {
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
            inspect_arrow_body(visitor, &arrow.params, &arrow.body)
        }
        Expression::FunctionExpression(func) => func
            .body
            .as_ref()
            .and_then(|body| inspect_body(visitor, &func.params, |f| f.visit_function_body(body))),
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
        || !visitor.queue_classes.is_empty()
        || !visitor.namespace_imports.is_empty()
}

fn inspect_arrow_body<'a>(
    visitor: &QueueVisitor<'a>,
    params: &FormalParameters<'a>,
    body: &ArrowFunctionBody<'a>,
) -> Option<FactoryBodyDefaults> {
    inspect_body(visitor, params, |finder| {
        finder.visit_arrow_function_body(body);
    })
}

fn inspect_body<'a>(
    visitor: &QueueVisitor<'a>,
    params: &FormalParameters<'a>,
    visit: impl FnOnce(&mut QueueNewFinder<'a, '_>),
) -> Option<FactoryBodyDefaults> {
    let param_names = params
        .items
        .iter()
        .map(|param| match &param.pattern {
            BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
            BindingPattern::AssignmentPattern(assign) => match &assign.left {
                BindingPattern::BindingIdentifier(id) => Some(id.name.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<_>>();
    let mut finder = QueueNewFinder {
        visitor,
        param_names: &param_names,
        count: 0,
        result: None,
    };
    visit(&mut finder);
    (finder.count == 1).then_some(finder.result).flatten()
}

fn read_new_defaults(
    visitor: &QueueVisitor<'_>,
    new_expr: &NewExpression<'_>,
    param_index: &impl Fn(&str) -> Option<usize>,
) -> Option<FactoryBodyDefaults> {
    let Some(arg) = new_expr.arguments.get(1) else {
        return Some(FactoryBodyDefaults {
            evidence: JobOptionEvidence::default(),
            passthrough: None,
        });
    };
    if matches!(arg, Argument::SpreadElement(_)) {
        return Some(FactoryBodyDefaults {
            evidence: JobOptionEvidence::open(),
            passthrough: None,
        });
    }
    let expr = unwrap_ts_wrappers(arg.as_expression()?);
    match expr {
        Expression::Identifier(id) => {
            if let Some(index) = param_index(id.name.as_str()) {
                Some(FactoryBodyDefaults {
                    evidence: JobOptionEvidence::default(),
                    passthrough: Some((index, PassthroughKind::OptionsAfterDefaults)),
                })
            } else {
                Some(FactoryBodyDefaults {
                    evidence: queue_defaults_with_flag(expr, &visitor.object_bindings).1,
                    passthrough: None,
                })
            }
        }
        Expression::ObjectExpression(object) => Some(options::inspect_options_object(
            visitor,
            object,
            param_index,
        )),
        _ => Some(FactoryBodyDefaults {
            evidence: queue_defaults_with_flag(expr, &visitor.object_bindings).1,
            passthrough: None,
        }),
    }
}

struct QueueNewFinder<'a, 'b> {
    visitor: &'b QueueVisitor<'a>,
    param_names: &'b [Option<&'b str>],
    count: usize,
    result: Option<FactoryBodyDefaults>,
}

impl<'a> Visit<'a> for QueueNewFinder<'a, '_> {
    fn visit_new_expression(&mut self, new_expr: &NewExpression<'a>) {
        if self.visitor.is_queue_constructor(&new_expr.callee) {
            self.count += 1;
            if self.count == 1 {
                let param_index = |name: &str| {
                    self.param_names
                        .iter()
                        .position(|param| *param == Some(name))
                };
                self.result = read_new_defaults(self.visitor, new_expr, &param_index);
            } else {
                self.result = None;
            }
        }
        walk::walk_new_expression(self, new_expr);
    }
    fn visit_function(&mut self, _func: &Function<'a>, _flags: oxc_syntax::scope::ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _arrow: &ArrowFunctionExpression<'a>) {}
    fn visit_class(&mut self, _class: &Class<'a>) {}
}
