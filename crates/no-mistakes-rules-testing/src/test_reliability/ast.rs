use super::{Location, Origin, Shape, SourceDemand};
use no_mistakes_ts_facts::{ast::property_key_name, syntax_helpers::unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, Program};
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

#[cfg(test)]
mod tests;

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
    if demand.standard_tests || demand.playwright_tests {
        collector.collect_calls();
    }
    drop_repeated_unverified(&mut collector.locations);
    collector.locations
}

/// A setting that some configuration proves needs no second, unverified result
/// from another one.
fn drop_repeated_unverified(locations: &mut Vec<Location>) {
    let has_removable = locations.iter().any(|loc| {
        matches!(
            loc.shape,
            Shape::ReplaceableRetry(..) | Shape::ReplaceableSerial(_) | Shape::UnreadSerial(_)
        )
    });
    if !has_removable {
        return;
    }
    let mut proven_retries = rustc_hash::FxHashSet::default();
    let mut proven_serial = rustc_hash::FxHashSet::default();
    for known in locations.iter() {
        match known.shape {
            Shape::Retry(target, count) => {
                proven_retries.insert((target, count, known.line, known.project.clone()));
            }
            Shape::Serial(target) => {
                proven_serial.insert((target, known.line, known.project.clone()));
            }
            _ => {}
        }
    }
    locations.retain(|loc| match loc.shape {
        Shape::ReplaceableRetry(target, count) => {
            !proven_retries.contains(&(target, count, loc.line, loc.project.clone()))
        }
        Shape::ReplaceableSerial(target) | Shape::UnreadSerial(target) => {
            !proven_serial.contains(&(target, loc.line, loc.project.clone()))
        }
        _ => true,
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
