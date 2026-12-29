use super::{Location, Origin, Shape, SourceDemand};
use no_mistakes_ts_facts::{ast::property_key_name, syntax_helpers::unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, Program};
use oxc_semantic::Semantic;
use oxc_span::{GetSpan, Span};

pub use no_mistakes_testing_engine::test_reliability::playwright_provenance_ast::{
    bindings, fixture_initializers, playwright_bindings, playwright_wrappers,
};
mod calls;
mod configs;
pub use configs::{collect_exported_project_lists, has_local_project_list_exports};
mod dedup;
use dedup::drop_repeated_unverified;
mod factories;

#[cfg(test)]
mod escape_tests;
#[cfg(test)]
mod guard_bun_tests;
#[cfg(test)]
mod guard_extra2_tests;
#[cfg(test)]
mod guard_extra3_tests;
#[cfg(test)]
mod guard_extra4_tests;
#[cfg(test)]
mod guard_extra5_tests;
#[cfg(test)]
mod guard_extra6_tests;
#[cfg(test)]
mod guard_extra7_tests;
#[cfg(test)]
mod guard_extra_tests;
#[cfg(test)]
mod guard_tests;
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
            demand.playwright_tests
                || demand.vitest_config
                || demand.playwright_config
                || demand.playwright_factory,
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
        drop_repeated_unverified(&mut collector.locations, 0);
    }
    if demand.playwright_factory {
        collector.collect_playwright_factory(program);
    }
    if demand.standard_tests || demand.playwright_tests {
        collector.collect_calls();
    }
    collector.locations
}

struct Collector<'scope, 'ast> {
    bindings: bindings::Bindings<'scope, 'ast>,
    demand: SourceDemand,
    line_starts: Vec<usize>,
    locations: Vec<Location>,
    read_constants: configs::ReadConstants<'ast>,
}

impl<'ast> Collector<'_, 'ast> {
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
        options: &'ast ObjectExpression<'ast>,
        choices: &configs::Choices<'ast>,
    ) {
        let Some(property) = property(options, "retry") else {
            return;
        };
        let replaceable = options
            .properties
            .iter()
            .rev()
            .take_while(|entry| entry.span().start > property.key_span.start)
            .any(|entry| match entry {
                ObjectPropertyKind::SpreadProperty(_) => true,
                ObjectPropertyKind::ObjectProperty(p) => property_key_name(&p.key).is_none(),
                ObjectPropertyKind::MethodProperty(m) => property_key_name(&m.key).is_none(),
            });
        // Only Vitest object options carry a count. Keep the scalar evaluator's
        // condition tracking for numeric expressions and runtime guards.
        if property
            .value
            .is_some_and(|value| literal_object(self.resolve_const(value)).is_some())
        {
            let found = self.vitest_value(shape, property.value, choices, !replaceable);
            self.record(found, property.key_span, None);
            return;
        }
        let found = match property.value.map(|v| self.retry_count_under(v, choices)) {
            Some(configs::RetryEval::Known(count)) if replaceable => {
                Shape::ReplaceableRetry(shape, Some(count))
            }
            Some(configs::RetryEval::Known(count)) => Shape::Retry(shape, Some(count)),
            Some(configs::RetryEval::Unanalyzable) => {
                Shape::UnreadRetry(shape, super::Position::Condition)
            }
            Some(configs::RetryEval::Unverified) | None => Shape::Retry(shape, None),
        };
        self.record(found, property.key_span, None);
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

fn literal_retry_count(expression: &Expression<'_>) -> Option<u64> {
    match unwrap_ts_wrappers(expression) {
        Expression::NumericLiteral(number) => {
            let value = number.value;
            (value >= 0.0 && value < u64::MAX as f64 && value.fract() == 0.0)
                .then_some(value as u64)
        }
        _ => None,
    }
}
