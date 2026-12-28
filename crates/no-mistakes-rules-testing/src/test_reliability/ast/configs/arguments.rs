use super::{exports::Export, Collector, Configs, Runner, Shape};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn config_with_argument(
        &mut self,
        export: Option<&Export<'ast>>,
        configs: &Configs<'ast>,
        runner: Runner,
    ) {
        let value = match export {
            Some(Export::Value(value)) => Some(*value),
            _ => None,
        };
        self.config_value(value, configs, runner);
    }

    pub(in super::super) fn config_value(
        &mut self,
        value: Option<&'ast Expression<'ast>>,
        configs: &Configs<'ast>,
        runner: Runner,
    ) {
        let start = self.locations.len();
        self.runner_config(configs, runner);
        // Only a call that is the entire exported or returned expression can
        // be replaced without reconsidering surrounding spreads and overrides.
        let Some(value) = value else {
            return;
        };
        let Expression::CallExpression(call) = unwrap_ts_wrappers(value) else {
            return;
        };
        let [arg] = call.arguments.as_slice() else {
            return;
        };
        let Some(value) = arg.as_expression() else {
            return;
        };
        let [location] = &self.locations[start..] else {
            return;
        };
        if call.optional
            || self.merged_arguments(call, runner).is_some()
            || !matches!(location.shape, Shape::UnreadRetry(..))
            || !location.settings_import.as_ref().is_some_and(|s| s.called)
        {
            return;
        }
        let inner = self.configs(value, runner);
        self.runner_config(&inner, runner);
        let argument = self.locations.split_off(start + 1);
        if let Some(settings) = &mut self.locations[start].settings_import {
            settings.argument = Some(argument);
        }
    }

    fn runner_config(&mut self, configs: &Configs<'ast>, runner: Runner) {
        if runner == Runner::Vitest {
            self.vitest_config(configs);
        } else {
            self.playwright_config(configs);
        }
    }
}
