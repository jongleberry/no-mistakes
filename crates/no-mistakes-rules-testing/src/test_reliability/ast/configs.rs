use super::{bindings::Runner, property, test_static_alternatives, Collector, Shape, SourceDemand};
use no_mistakes_ts_facts::ast::js_literal;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{AssignmentTarget, Expression, ObjectExpression, Program, Statement};
use oxc_syntax::operator::AssignmentOperator;

mod layers;
mod returns;
use layers::Layers;

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn collect_config(&mut self, program: &'ast Program<'ast>, demand: SourceDemand) {
        let Some(export) = program
            .body
            .iter()
            .rev()
            .find_map(|statement| match statement {
                Statement::ExportDefaultDeclaration(export) => export.declaration.as_expression(),
                Statement::ExpressionStatement(statement) => {
                    self.commonjs_export(&statement.expression)
                }
                _ => None,
            })
        else {
            return;
        };
        if demand.vitest_config {
            let config = self.config_layers(export, Runner::Vitest);
            self.vitest_config(&config);
        }
        if demand.playwright_config {
            let config = self.config_layers(export, Runner::Playwright);
            self.playwright_options(&config, None);
            for project in self.projects_by_name(&config, Runner::Playwright) {
                self.playwright_options(&project, project.project_name().as_deref());
            }
        }
    }

    fn vitest_config(&mut self, root: &Layers<'ast>) {
        let test = root.nested("test");
        self.vitest_retry(&test);
        for project in self.projects(&test, Runner::Vitest) {
            self.vitest_retry(&project.nested("test"));
        }
    }

    fn vitest_retry(&mut self, test: &Layers<'ast>) {
        if let Some(retry) = test.property("retry") {
            self.property_retry("Vitest test.retry", retry, test.project_name().as_deref());
        }
    }

    fn playwright_options(&mut self, config: &Layers<'ast>, project: Option<&str>) {
        if let Some(retries) = config.property("retries") {
            self.property_retry("Playwright retries", retries, project);
        }
        if let Some(workers) = config.property("workers").filter(|option| {
            option.value.is_some_and(|expression| {
                test_static_alternatives(
                    expression,
                    &|value| matches!(value, Expression::NumericLiteral(number) if number.value == 1.0),
                )
            })
        }) {
            self.record(
                Shape::Serial("Playwright workers: 1"),
                workers.key_span,
                project,
            );
        }
        if let Some(parallel) = config.property("fullyParallel").filter(|option| {
            option.value.is_some_and(|expression| {
                test_static_alternatives(
                    expression,
                    &|value| matches!(value, Expression::BooleanLiteral(boolean) if !boolean.value),
                )
            })
        }) {
            self.record(
                Shape::Serial("Playwright fullyParallel: false"),
                parallel.key_span,
                project,
            );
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
    match unwrap_ts_wrappers(property(object, "name")?.value?) {
        Expression::StringLiteral(name) => Some(js_literal(name)),
        _ => None,
    }
}
