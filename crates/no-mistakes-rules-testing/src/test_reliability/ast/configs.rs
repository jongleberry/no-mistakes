use super::{
    bindings::Runner, property, retry_count, test_static_alternatives, Collector, Shape,
    SourceDemand,
};
use no_mistakes_ts_facts::ast::js_literal;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentTarget, ExportDefaultDeclarationKind, Expression, Function, ObjectExpression,
    Program, Statement,
};
use oxc_syntax::operator::AssignmentOperator;

mod choices;
mod layers;
mod read;
mod returns;

use layers::{Config, Configs, Setting};

/// The configurations of constants that were read before. A constant that names
/// another one twice would double the work at each step.
#[derive(Default)]
pub(super) struct ReadConstants<'ast>(
    std::cell::RefCell<rustc_hash::FxHashMap<(usize, bool), Configs<'ast>>>,
);

/// What a config file exports.
enum Export<'ast> {
    Value(&'ast Expression<'ast>),
    /// `export default function ({ mode }) { ... }`, which is a declaration.
    Callback(&'ast Function<'ast>),
}

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn collect_config(&mut self, program: &'ast Program<'ast>, demand: SourceDemand) {
        let Some(export) = program
            .body
            .iter()
            .rev()
            .find_map(|statement| match statement {
                Statement::ExportDefaultDeclaration(export) => match &export.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                        Some(Export::Callback(function))
                    }
                    declaration => declaration.as_expression().map(Export::Value),
                },
                Statement::ExpressionStatement(statement) => self
                    .commonjs_export(&statement.expression)
                    .map(Export::Value),
                _ => None,
            })
        else {
            return;
        };
        if demand.vitest_config {
            for config in self.exported_configs(&export, Runner::Vitest).0 {
                self.vitest_config(&config);
            }
        }
        if demand.playwright_config {
            for config in self.exported_configs(&export, Runner::Playwright).0 {
                self.playwright_options(&config, None);
                for (name, project) in self.projects_by_name(&config, Runner::Playwright) {
                    for project in project.0 {
                        self.playwright_options(&project, name.as_deref());
                    }
                }
            }
        }
    }

    fn exported_configs(&self, export: &Export<'ast>, runner: Runner) -> Configs<'ast> {
        match export {
            Export::Value(expression) => self.configs(expression, runner),
            Export::Callback(function) if runner == Runner::Vitest => {
                self.returned_configs(function.body.as_deref(), runner)
            }
            Export::Callback(_) => Configs::unread(),
        }
    }

    fn vitest_config(&mut self, root: &Config<'ast>) {
        let test = root.nested("test");
        self.vitest_retry(&test);
        for project in self.projects(&test, Runner::Vitest) {
            for project in project.0 {
                self.vitest_retry(&project.nested("test"));
            }
        }
    }

    fn vitest_retry(&mut self, test: &Config<'ast>) {
        let project = test.project_name();
        for retry in test.settings("retry") {
            self.setting_retry("Vitest test.retry", retry, project.as_deref());
        }
    }

    fn playwright_options(&mut self, config: &Config<'ast>, project: Option<&str>) {
        for retries in config.settings("retries") {
            self.setting_retry("Playwright retries", retries, project);
        }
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

    fn commonjs_export(
        &self,
        expression: &'ast Expression<'ast>,
    ) -> Option<&'ast Expression<'ast>> {
        let Expression::AssignmentExpression(assignment) = unwrap_ts_wrappers(expression) else {
            return None;
        };
        let AssignmentTarget::StaticMemberExpression(member) = &assignment.left else {
            return None;
        };
        let Expression::Identifier(module) = unwrap_ts_wrappers(&member.object) else {
            return None;
        };
        (assignment.operator == AssignmentOperator::Assign
            && member.property.name == "exports"
            && module.name == "module"
            && self.bindings.symbol(module).is_none())
        .then_some(&assignment.right)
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

pub(super) fn project_name<'a>(
    object: &'a ObjectExpression<'a>,
) -> Option<std::borrow::Cow<'a, str>> {
    literal_name(property(object, "name")?.value?)
}

fn literal_name<'a>(value: &'a Expression<'a>) -> Option<std::borrow::Cow<'a, str>> {
    match unwrap_ts_wrappers(value) {
        Expression::StringLiteral(name) => Some(js_literal(name)),
        _ => None,
    }
}
