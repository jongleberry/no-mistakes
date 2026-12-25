use super::super::{bindings::Runner, Collector, ConfigProperty};
use super::combinations::Configs;
use super::layers::{Config, Layer, Source};
use super::unread::Unread;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, StaticMemberExpression};
use oxc_span::GetSpan;
use oxc_syntax::operator::LogicalOperator;

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn read_configs(
        &self,
        expression: &'ast Expression<'ast>,
        runner: Runner,
    ) -> Configs<'ast> {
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
            Expression::CallExpression(call) if self.merges_configs(call, runner) => {
                let arguments = call.arguments.iter();
                let read = arguments.map(|argument| match argument.as_expression() {
                    Some(value) => self.configs(value, runner),
                    None => Configs::unread_part(Unread::at(argument.span())),
                });
                Configs::merged(read.collect())
            }
            Expression::CallExpression(call) => self
                .called_configs(call, runner)
                .unwrap_or_else(|| Configs::unread(expression)),
            Expression::AwaitExpression(awaited) => self.configs(&awaited.argument, runner),
            value if self.sets_nothing(value) || self.is_runner_default(value) => Configs::empty(),
            Expression::StaticMemberExpression(member) => self
                .member_configs(member, runner)
                .unwrap_or_else(|| Configs::unread(expression)),
            // Only Vite and Vitest call an exported function.
            _ => match self.local_function(expression) {
                Some(function) if runner == Runner::Vitest => {
                    self.returned_configs(function, runner)
                }
                _ => Configs::unread(expression),
            },
        }
    }

    /// `shared.test`, where this file shows all of `shared`.
    fn member_configs(
        &self,
        member: &'ast StaticMemberExpression<'ast>,
        runner: Runner,
    ) -> Option<Configs<'ast>> {
        if !self.read_constants.step() {
            return None;
        }
        let objects = self.configs(&member.object, runner);
        let name = member.property.name.as_str();
        let mut layers = objects.0.iter().flat_map(|config| &config.layers);
        let read = !layers.any(|layer| matches!(layer.source, Source::Unread(_)));
        read.then(|| {
            let objects = objects.0.iter();
            Configs::either(objects.map(|object| self.nested(object, name, runner)))
        })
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
