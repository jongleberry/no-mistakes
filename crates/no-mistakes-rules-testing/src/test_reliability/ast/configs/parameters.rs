use super::super::{bindings::Runner, Collector};
use super::combinations::Configs;
use super::counts::{held, Held};
use super::functions::LocalFunction;
use super::unread::Unread;
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{Argument, BindingPattern, CallExpression, Expression, ObjectPattern};
use oxc_span::GetSpan;

/// The settings that these rules judge, and what holds them.
const JUDGED: [&str; 6] = [
    "test",
    "projects",
    "retry",
    "retries",
    "workers",
    "fullyParallel",
];

impl<'ast> Collector<'_, 'ast> {
    /// Binds the parameters of `function` to what `call` passes.
    pub(super) fn bind_arguments(
        &self,
        function: LocalFunction<'ast>,
        call: &'ast CallExpression<'ast>,
        runner: Runner,
    ) {
        for (index, parameter) in function.params().items.iter().enumerate() {
            let mut before = call.arguments.iter().take(index + 1);
            let (configs, value) = if let Some(spread) = before.find(|one| one.is_spread()) {
                let unread = Configs::unread_part(Unread::at(spread.span()));
                (unread, Held::Unread)
            } else {
                let argument = call.arguments.get(index).and_then(Argument::as_expression);
                self.held_configs(argument.or(parameter.initializer.as_deref()), runner)
            };
            self.bind_pattern(&parameter.pattern, configs, value, runner);
        }
    }

    /// A missing value is `undefined`, which sets nothing.
    fn held_configs(
        &self,
        value: Option<&'ast Expression<'ast>>,
        runner: Runner,
    ) -> (Configs<'ast>, Held<'ast>) {
        match value {
            Some(value) => (self.configs(value, runner), Held::Value(value)),
            None => (Configs::empty(), Held::Nothing),
        }
    }

    /// Binds the first parameter of a `map` callback to the projects of the
    /// list. A list of plain values, such as names, has none.
    pub(super) fn bind_element(
        &self,
        callback: LocalFunction<'ast>,
        elements: Vec<Configs<'ast>>,
        runner: Runner,
    ) {
        if let Some(first) = callback.params().items.first() {
            if !elements.is_empty() {
                let configs = Configs::either(elements);
                self.bind_pattern(&first.pattern, configs, Held::Unread, runner);
            }
        }
    }

    fn bind_pattern(
        &self,
        pattern: &'ast BindingPattern<'ast>,
        configs: Configs<'ast>,
        value: Held<'ast>,
        runner: Runner,
    ) {
        if let BindingPattern::ObjectPattern(pattern) = pattern {
            self.bind_members(pattern, &configs, runner);
        } else if let Some(symbol) = pattern
            .get_binding_identifier()
            .and_then(|name| name.symbol_id.get())
        {
            self.read_constants.bind(symbol, configs, value);
        }
    }

    /// `({ name, retries = 0, ...rest }) => ...`
    fn bind_members(
        &self,
        pattern: &'ast ObjectPattern<'ast>,
        configs: &Configs<'ast>,
        runner: Runner,
    ) {
        let mut rest = true;
        for property in &pattern.properties {
            let Some(name) = property_key_name(&property.key) else {
                rest = false;
                continue;
            };
            rest &= !JUDGED.contains(&name.as_ref());
            let (target, default) = match &property.value {
                BindingPattern::AssignmentPattern(target) => (&target.left, Some(&target.right)),
                target => (target, None),
            };
            let nested = configs.0.iter();
            let nested = Configs::either(nested.map(|config| self.nested(config, &name, runner)));
            for value in held(configs, &name) {
                let (configs, value) = match value {
                    Held::Nothing => self.held_configs(default, runner),
                    value => (nested.clone(), value),
                };
                self.bind_pattern(target, configs, value, runner);
            }
        }
        // The rest has what a rule judges only when no name above took it out.
        if let Some(target) = pattern.rest.as_ref().filter(|_| rest) {
            self.bind_pattern(&target.argument, configs.clone(), Held::Unread, runner);
        }
    }
}
