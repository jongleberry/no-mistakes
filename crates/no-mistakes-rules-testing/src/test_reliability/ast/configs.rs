use super::{
    bindings::Runner, retry_count, test_static_alternatives, Collector, Shape, SourceDemand,
};
use no_mistakes_ts_facts::ast::js_literal;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, Program};

mod choices;
mod combinations;
mod exports;
mod layers;
mod projects;
mod read;
mod returns;
mod unread;

pub(super) use combinations::Configs;
use layers::{Config, Setting};

/// The configurations of constants that were read before. A constant that names
/// another one twice would double the work at each step.
#[derive(Default)]
pub(super) struct ReadConstants<'ast>(
    std::cell::RefCell<rustc_hash::FxHashMap<(usize, bool), Configs<'ast>>>,
);

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn collect_config(&mut self, program: &'ast Program<'ast>, demand: SourceDemand) {
        let export = self.config_export(program);
        if demand.vitest_config {
            let configs = self.exported_configs(export.as_ref(), Runner::Vitest);
            self.vitest_config(&configs);
        }
        if demand.playwright_config {
            let configs = self.exported_configs(export.as_ref(), Runner::Playwright);
            self.playwright_config(&configs);
        }
    }

    fn vitest_config(&mut self, roots: &Configs<'ast>) {
        for test in self.vitest_tests(roots) {
            self.vitest_retry(&test);
            for project in self.projects(&test, Runner::Vitest) {
                for test in self.vitest_tests(&project) {
                    self.vitest_retry(&test);
                }
            }
        }
    }

    /// The `test` blocks of `configs`.
    fn vitest_tests(&self, configs: &Configs<'ast>) -> Vec<Config<'ast>> {
        let configs = configs.0.iter();
        Configs::either(configs.map(|config| self.nested(config, "test", Runner::Vitest))).0
    }

    fn vitest_retry(&mut self, test: &Config<'ast>) {
        let project = test.project_name();
        for retry in test.settings("retry") {
            self.setting_retry("Vitest test.retry", retry, project.as_deref());
        }
        self.record_unread("Vitest test.retry", test, "retry", project.as_deref());
    }

    pub(super) fn playwright_config(&mut self, configs: &Configs<'ast>) {
        for config in &configs.0 {
            self.playwright_options(config, None);
            for (name, project) in self.projects_by_name(config, Runner::Playwright) {
                for project in project.0 {
                    self.playwright_options(&project, name.as_deref());
                }
            }
        }
    }

    fn playwright_options(&mut self, config: &Config<'ast>, project: Option<&str>) {
        for retries in config.settings("retries") {
            self.setting_retry("Playwright retries", retries, project);
        }
        self.record_unread("Playwright retries", config, "retries", project);
        self.serial_setting(
            config,
            "workers",
            "Playwright workers: 1",
            project,
            |value| matches!(value, Expression::NumericLiteral(number) if number.value == 1.0),
        );
        self.serial_setting(
            config,
            "fullyParallel",
            "Playwright fullyParallel: false",
            project,
            |value| matches!(value, Expression::BooleanLiteral(boolean) if !boolean.value),
        );
    }

    /// Records a count, as unverified when another value may replace it.
    fn setting_retry(&mut self, target: &'static str, setting: Setting<'_>, project: Option<&str>) {
        if setting.certain {
            return self.property_retry(target, setting.property, project);
        }
        let count = setting.property.value.and_then(retry_count);
        let shape = Shape::ReplaceableRetry(target, count);
        self.record(shape, setting.property.key_span, project);
    }

    /// Records each value of `name` that has a branch for which `serial` holds.
    fn serial_setting(
        &mut self,
        config: &Config<'ast>,
        name: &str,
        target: &'static str,
        project: Option<&str>,
        serial: impl Fn(&Expression<'_>) -> bool,
    ) {
        for setting in config.settings(name) {
            let value = setting.property.value;
            if value.is_some_and(|value| test_static_alternatives(value, &serial)) {
                let shape = if setting.certain {
                    Shape::Serial(target)
                } else {
                    Shape::ReplaceableSerial(target)
                };
                self.record(shape, setting.property.key_span, project);
            }
        }
    }

    fn resolve_const(&self, expression: &'ast Expression<'ast>) -> &'ast Expression<'ast> {
        if let Expression::Identifier(identifier) = unwrap_ts_wrappers(expression) {
            return self
                .bindings
                .constant_initializer(identifier)
                .unwrap_or(expression);
        }
        expression
    }
}

fn literal_name<'a>(value: &'a Expression<'a>) -> Option<std::borrow::Cow<'a, str>> {
    match unwrap_ts_wrappers(value) {
        Expression::StringLiteral(name) => Some(js_literal(name)),
        _ => None,
    }
}
