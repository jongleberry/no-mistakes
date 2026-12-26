use super::{Location, Origin, Shape, SourceDemand};
use no_mistakes_ts_facts::{
    ast::{js_literal, property_key_name},
    syntax_helpers::unwrap_ts_wrappers,
};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, Program};
use oxc_ast_visit::Visit;
use oxc_semantic::Semantic;
use oxc_span::{GetSpan, Span};

mod bindings;
mod calls;
mod playwright_bindings;
mod playwright_fixture_initializers;
mod playwright_wrappers;
pub use playwright_fixture_initializers::fixture_initializers;
mod configs;
pub use configs::{collect_exported_project_lists, has_local_project_list_exports};
mod factories;

pub fn collect<'a>(
    demand: SourceDemand,
    source: &str,
    program: &'a Program<'a>,
    semantic: &Semantic<'a>,
) -> Vec<Location> {
    let mut collector = Collector {
        bindings: bindings::Bindings::new(
            program,
            semantic,
            demand.vitest_globals,
            demand.playwright_tests || demand.vitest_config || demand.playwright_config,
        ),
        demand,
        line_starts: std::iter::once(0)
            .chain(source.match_indices('\n').map(|(offset, _)| offset + 1))
            .collect(),
        locations: Vec::new(),
        read_constants: configs::ReadConstants::default(),
    };
    if demand.vitest_config || demand.playwright_config {
        collector.collect_config(program, demand);
    }
    if demand.playwright_factory {
        collector.collect_playwright_factory(program);
    }
    drop_repeated_unverified(&mut collector.locations);
    if demand.standard_tests || demand.playwright_tests {
        collector.visit_program(program);
    }
    collector.locations
}

/// A setting that some configuration proves needs no second, unverified result
/// from another one.
fn drop_repeated_unverified(locations: &mut Vec<Location>) {
    let proven: Vec<_> = locations
        .iter()
        .filter(|known| matches!(known.shape, Shape::Retry(..) | Shape::Serial(_)))
        .map(|known| (known.shape, known.line, known.project.clone()))
        .collect();
    locations.retain(|location| {
        !proven.iter().any(|(shape, line, project)| {
            let same = match (location.shape, *shape) {
                (Shape::ReplaceableRetry(target, count), Shape::Retry(known, proven)) => {
                    target == known && count == proven
                }
                (Shape::ReplaceableSerial(target), Shape::Serial(known)) => target == known,
                _ => false,
            };
            same && *line == location.line && *project == location.project
        })
    });
}

struct Collector<'scope, 'ast> {
    bindings: bindings::Bindings<'scope, 'ast>,
    demand: SourceDemand,
    line_starts: Vec<usize>,
    locations: Vec<Location>,
    read_constants: configs::ReadConstants<'ast>,
}

impl Collector<'_, '_> {
    fn record(&mut self, shape: Shape, span: Span, project: Option<&str>) {
        self.locations.push(self.location(shape, span, project));
    }
    fn location(&self, shape: Shape, span: Span, project: Option<&str>) -> Location {
        Location {
            shape,
            line: self
                .line_starts
                .partition_point(|offset| *offset <= span.start as usize),
            project: project.map(str::to_owned),
            origin: Origin::Settings,
            playwright_import: None,
            playwright_candidates: Vec::new(),
            playwright_binding: None,
            playwright_wrappers: Vec::new(),
            malformed_playwright_fixture: None,
            resolved_playwright_exports: Vec::new(),
            unresolved_reason: None,
            settings_import: None,
            factory: None,
            resolved_projects: None,
        }
    }

    fn property_retry(
        &mut self,
        shape: &'static str,
        property: ConfigProperty<'_>,
        project: Option<&str>,
    ) {
        self.record(
            Shape::Retry(shape, property.value.and_then(retry_count)),
            property.key_span,
            project,
        );
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ConfigProperty<'a> {
    pub key_span: Span,
    pub value: Option<&'a Expression<'a>>,
}

fn property<'a>(object: &'a ObjectExpression<'a>, name: &str) -> Option<ConfigProperty<'a>> {
    entry(&object.properties, name)
}

fn entry<'a>(entries: &'a [ObjectPropertyKind<'a>], name: &str) -> Option<ConfigProperty<'a>> {
    entries.iter().rev().find_map(|prop| match prop {
        ObjectPropertyKind::ObjectProperty(property)
            if property_key_name(&property.key).as_deref() == Some(name) =>
        {
            Some(ConfigProperty {
                key_span: property.key.span(),
                value: Some(&property.value),
            })
        }
        ObjectPropertyKind::MethodProperty(property)
            if property_key_name(&property.key).as_deref() == Some(name) =>
        {
            Some(ConfigProperty {
                key_span: property.key.span(),
                value: None,
            })
        }
        _ => None,
    })
}

fn literal_object<'a>(expression: &'a Expression<'a>) -> Option<&'a ObjectExpression<'a>> {
    match unwrap_ts_wrappers(expression) {
        Expression::ObjectExpression(object) => Some(object),
        _ => None,
    }
}

fn retry_count(expression: &Expression<'_>) -> Option<u64> {
    match unwrap_ts_wrappers(expression) {
        Expression::NumericLiteral(number) => {
            let value = number.value;
            (value >= 0.0 && value < u64::MAX as f64 && value.fract() == 0.0)
                .then_some(value as u64)
        }
        Expression::UnaryExpression(argument)
            if argument.operator == oxc_syntax::operator::UnaryOperator::UnaryPlus =>
        {
            retry_count(&argument.argument)
        }
        Expression::ConditionalExpression(branch) => {
            Some(retry_count(&branch.consequent)?.max(retry_count(&branch.alternate)?))
        }
        _ => None,
    }
}

fn literal_string_is(expression: &Expression<'_>, expected: &str) -> bool {
    test_static_alternatives(
        expression,
        &|value| matches!(value, Expression::StringLiteral(text) if js_literal(text).as_ref() == expected),
    )
}

fn test_static_alternatives(
    expression: &Expression<'_>,
    predicate: &impl Fn(&Expression<'_>) -> bool,
) -> bool {
    match unwrap_ts_wrappers(expression) {
        Expression::ConditionalExpression(branch) => {
            test_static_alternatives(&branch.consequent, predicate)
                || test_static_alternatives(&branch.alternate, predicate)
        }
        leaf => predicate(leaf),
    }
}
