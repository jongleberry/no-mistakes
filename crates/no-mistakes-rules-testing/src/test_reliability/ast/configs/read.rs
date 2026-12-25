use super::super::{bindings::Runner, Collector, ConfigProperty};
use super::combinations::Configs;
use super::layers::{Config, Layer, Source};
use super::returns::collect_returns;
use super::unread::Unread;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    CallExpression, Expression, FunctionBody, ObjectExpression, ObjectPropertyKind,
};
use oxc_span::GetSpan;
use oxc_syntax::operator::LogicalOperator;

impl<'ast> Collector<'_, 'ast> {
    /// Every configuration that `expression` can evaluate to.
    pub(in super::super) fn configs(
        &self,
        expression: &'ast Expression<'ast>,
        runner: Runner,
    ) -> Configs<'ast> {
        let resolved = self.resolve_const(expression);
        if std::ptr::eq(resolved, expression) {
            return self.read_configs(expression, runner);
        }
        let key = (
            std::ptr::from_ref(resolved).addr(),
            runner == Runner::Vitest,
        );
        if let Some(known) = self.read_constants.0.borrow().get(&key) {
            return known.clone();
        }
        let configs = self.read_configs(resolved, runner);
        self.read_constants
            .0
            .borrow_mut()
            .insert(key, configs.clone());
        configs
    }

    fn read_configs(&self, expression: &'ast Expression<'ast>, runner: Runner) -> Configs<'ast> {
        match unwrap_ts_wrappers(expression) {
            Expression::ObjectExpression(object) => self.object_configs(object, runner),
            Expression::ConditionalExpression(choice) => Configs::either([
                self.configs(&choice.consequent, runner)
                    .when(&choice.test, true),
                self.configs(&choice.alternate, runner)
                    .when(&choice.test, false),
            ]),
            // `...(ci && { retry: 2 })` sets nothing when the condition is false.
            Expression::LogicalExpression(choice) if choice.operator == LogicalOperator::And => {
                Configs::either([
                    self.configs(&choice.right, runner).when(&choice.left, true),
                    Configs::empty().when(&choice.left, false),
                ])
            }
            // Only Vite and Vitest call an exported function.
            Expression::ArrowFunctionExpression(arrow) if runner == Runner::Vitest => {
                match arrow.get_expression() {
                    Some(value) => self.configs(value, runner),
                    None => self.returned_configs(arrow.get_function_body(), runner),
                }
            }
            Expression::FunctionExpression(function) if runner == Runner::Vitest => {
                self.returned_configs(function.body.as_deref(), runner)
            }
            Expression::CallExpression(call) if self.merges_configs(call, runner) => {
                let arguments = call.arguments.iter();
                let read = arguments.map(|argument| match argument.as_expression() {
                    Some(value) => self.configs(value, runner),
                    None => Configs::unread_part(Unread::at(argument.span())),
                });
                Configs::merged(read.collect())
            }
            value if self.sets_nothing(value) => Configs::empty(),
            _ => Configs::unread(expression),
        }
    }

    /// `undefined`, `null` and `false`, as in `ci ? { retry: 2 } : undefined`.
    pub(super) fn sets_nothing(&self, value: &Expression<'ast>) -> bool {
        match value {
            Expression::NullLiteral(_) | Expression::BooleanLiteral(_) => true,
            Expression::Identifier(name) => {
                name.name == "undefined" && self.bindings.symbol(name).is_none()
            }
            _ => false,
        }
    }

    /// The entries of an object literal, and what it spreads between them.
    fn object_configs(
        &self,
        object: &'ast ObjectExpression<'ast>,
        runner: Runner,
    ) -> Configs<'ast> {
        let id = object.span.start;
        let mut parts = Vec::new();
        for entries in object.properties.chunk_by(|left, right| {
            !matches!(left, ObjectPropertyKind::SpreadProperty(_))
                && !matches!(right, ObjectPropertyKind::SpreadProperty(_))
        }) {
            parts.push(match entries {
                [ObjectPropertyKind::SpreadProperty(spread)] => {
                    self.spread_configs(&spread.argument, id, runner)
                }
                _ => Configs::layer(Layer {
                    source: Source::Entries(entries),
                    object: id,
                    certain: true,
                }),
            });
        }
        Configs::merged(parts)
    }

    /// The configurations of `argument` as entries of the object `id`. A merge
    /// of several objects joins nested values, which a spread does not.
    fn spread_configs(
        &self,
        argument: &'ast Expression<'ast>,
        id: u32,
        runner: Runner,
    ) -> Configs<'ast> {
        let mut configs = self.configs(argument, runner);
        for config in &mut configs.0 {
            let mut pairs = config.layers.windows(2);
            if pairs.any(|pair| pair[0].object != pair[1].object) {
                config.layers = Configs::unread(argument).0.remove(0).layers;
            }
            for layer in &mut config.layers {
                layer.object = id;
            }
        }
        configs
    }

    /// The configurations of every `return` of a function.
    pub(in super::super) fn returned_configs(
        &self,
        body: Option<&'ast FunctionBody<'ast>>,
        runner: Runner,
    ) -> Configs<'ast> {
        let Some(body) = body else {
            return Configs::empty();
        };
        let returned = collect_returns(body, self.bindings.semantic.nodes());
        if returned.is_empty() {
            return Configs::unread_part(Unread::at(body.span));
        }
        Configs::either(returned.into_iter().map(|returned| {
            let path = returned.path.into_iter();
            path.fold(
                self.configs(returned.value, runner),
                |configs, (test, taken)| configs.when(test, taken),
            )
        }))
    }

    fn merges_configs(&self, call: &CallExpression<'ast>, runner: Runner) -> bool {
        self.bindings
            .call(&call.callee)
            .is_some_and(|(owner, members)| {
                owner == runner
                    && matches!(
                        members.as_slice(),
                        ["defineConfig" | "defineProject" | "mergeConfig"]
                    )
            })
    }

    /// The configurations that `config` has under `name`.
    pub(super) fn nested(
        &self,
        config: &Config<'ast>,
        name: &str,
        runner: Runner,
    ) -> Configs<'ast> {
        let parts = config.parts(name).into_iter().map(|layer| {
            let read = match layer.property(name) {
                None => Configs::layer(layer),
                Some(ConfigProperty {
                    value: Some(value), ..
                }) => self.configs(value, runner),
                Some(method) => Configs::unread_part(Unread::at(method.key_span)),
            };
            if layer.certain {
                read
            } else {
                read.uncertain()
            }
        });
        Configs::merged(parts.collect()).within(config)
    }
}
