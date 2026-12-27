use super::{bindings::Runner, Collector, Shape, SourceDemand};
use crate::test_reliability::Position;
use no_mistakes_ts_facts::{ast::js_literal, syntax_helpers::unwrap_ts_wrappers};
use oxc_ast::ast::{Argument, Expression, Program};
use oxc_span::GetSpan;

mod alternatives;
mod arguments;
mod changes;
mod choices;
mod combinations;
mod commonjs;
mod condition;
mod constants;
mod exported_lists;
mod exports;
mod functions;
mod layers;
mod member_path;
mod origins;
mod project_list;
mod projects;
mod read;
mod returns;
mod unread;

pub(super) use alternatives::{RetryEval, SerialMatch};
pub(super) use choices::Choices;
pub(super) use combinations::Configs;
pub(super) use condition::ChoicesFeasibility;
pub(super) use constants::ReadConstants;
pub use exported_lists::{collect_exported_project_lists, has_local_project_list_exports};
pub(super) use functions::LocalFunction;
use layers::{Config, Setting};
pub(super) use origins::bound_name;

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn collect_config(&mut self, program: &'ast Program<'ast>, demand: SourceDemand) {
        let export = self.config_export(program);
        if demand.vitest_config {
            if let Some(projects) = self.workspace(export.as_ref()) {
                self.vitest_projects(projects);
            } else {
                let configs = self.exported_configs(export.as_ref(), Runner::Vitest);
                self.config_with_argument(export.as_ref(), &configs, Runner::Vitest);
            }
        }
        if demand.playwright_config {
            let configs = self.exported_configs(export.as_ref(), Runner::Playwright);
            self.config_with_argument(export.as_ref(), &configs, Runner::Playwright);
        }
    }

    fn vitest_config(&mut self, roots: &Configs<'ast>) {
        for test in self.vitest_tests(roots) {
            self.vitest_retry(&test);
            self.vitest_projects(self.projects(&test, Runner::Vitest));
        }
    }

    pub(super) fn vitest_projects(&mut self, projects: Vec<Configs<'ast>>) {
        for project in projects {
            for test in self.vitest_tests(&project) {
                self.vitest_retry(&test);
            }
        }
    }

    pub(super) fn playwright_project_list(&mut self, projects: Vec<Configs<'ast>>) {
        for (name, project) in self.merge_projects_by_name(projects) {
            for project in project.0 {
                self.playwright_retry_options(&project, name.as_deref());
            }
        }
    }

    fn vitest_tests(&self, configs: &Configs<'ast>) -> Vec<Config<'ast>> {
        let configs = configs.0.iter();
        Configs::either(configs.map(|config| self.test_blocks(config, Runner::Vitest))).0
    }

    fn vitest_retry(&mut self, test: &Config<'ast>) {
        let project = test.project_name(self);
        for mut retry in self.config_settings(test, "retry") {
            retry.certain &= test.unread(self, "retry").is_empty();
            self.setting_retry(Runner::Vitest, retry, project.as_deref());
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
        self.playwright_retry_options(config, project);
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

    pub(super) fn playwright_configure_options(
        &mut self,
        argument: &'ast Argument<'ast>,
        choices: &Choices<'ast>,
    ) {
        let configs = match argument.as_expression() {
            Some(e) => self.configs(e, Runner::Playwright),
            None => Configs::unread_part(unread::Unread::at(argument.span())),
        };
        let configs = self.within_choices(configs.standing(Position::Configure), choices);
        for config in &configs.0 {
            self.playwright_retry_options(config, None);
            self.serial_setting(
                config,
                "mode",
                "Playwright describe serial mode",
                None,
                |value| literal_name(value).as_deref() == Some("serial"),
            );
        }
    }

    fn playwright_retry_options(&mut self, config: &Config<'ast>, project: Option<&str>) {
        for retries in self.config_settings(config, "retries") {
            self.setting_retry(Runner::Playwright, retries, project);
        }
        self.record_unread("Playwright retries", config, "retries", project);
    }

    /// Records a count, as unverified when another value may replace it.
    fn setting_retry(&mut self, runner: Runner, setting: Setting<'ast>, project: Option<&str>) {
        if runner == Runner::Vitest {
            let shape =
                self.vitest_value(setting.property.value, &setting.choices, setting.certain);
            self.record(shape, setting.property.key_span, project);
            return;
        }
        let target = "Playwright retries";
        let eval = setting.property.value.map_or(RetryEval::Unverified, |v| {
            self.config_retry_count(v, &setting.choices)
        });
        let shape = match eval {
            RetryEval::Known(count) if setting.certain => Shape::Retry(target, Some(count)),
            RetryEval::Known(count) => Shape::ReplaceableRetry(target, Some(count)),
            RetryEval::Unverified if setting.certain => Shape::Retry(target, None),
            RetryEval::Unverified => Shape::ReplaceableRetry(target, None),
            RetryEval::Unanalyzable => Shape::UnreadRetry(target, Position::Condition),
        };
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
        for setting in self.config_settings(config, name) {
            let Some(value) = setting.property.value else {
                continue;
            };
            let shape = match self.serial_alternative(value, &setting.choices, &serial) {
                SerialMatch::Clean => continue,
                SerialMatch::Serial if setting.certain => Shape::Serial(target),
                SerialMatch::Serial => Shape::ReplaceableSerial(target),
                SerialMatch::Unanalyzable => Shape::UnreadSerial(target),
            };
            self.record(shape, setting.property.key_span, project);
        }
    }
}

fn literal_name<'a>(value: &'a Expression<'a>) -> Option<std::borrow::Cow<'a, str>> {
    match unwrap_ts_wrappers(value) {
        Expression::StringLiteral(name) => Some(js_literal(name)),
        _ => None,
    }
}
