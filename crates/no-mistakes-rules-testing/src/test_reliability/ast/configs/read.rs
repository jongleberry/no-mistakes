use super::super::{bindings::Runner, Collector, ConfigProperty};
use super::combinations::Configs;
use super::layers::{Config, Layer, Source};
use super::unread::Unread;
use crate::test_reliability::Position;
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectMethodKind, ObjectPropertyKind};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::LogicalOperator;

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn read_configs(
        &self,
        expression: &'ast Expression<'ast>,
        runner: Runner,
    ) -> Configs<'ast> {
        match unwrap_ts_wrappers(expression) {
            Expression::ObjectExpression(object) => self.object_configs(object, runner),
            Expression::ConditionalExpression(choice) => match self.const_bool(&choice.test, 0) {
                Some(true) => self.configs(&choice.consequent, runner),
                Some(false) => self.configs(&choice.alternate, runner),
                None => Configs::either([
                    self.when_choice(self.configs(&choice.consequent, runner), &choice.test, true),
                    self.when_choice(self.configs(&choice.alternate, runner), &choice.test, false),
                ]),
            },
            // `...(ci && { retry: 2 })` sets nothing when the condition is false.
            Expression::LogicalExpression(choice) if choice.operator == LogicalOperator::And => {
                match self.const_bool(&choice.left, 0) {
                    Some(true) => self.configs(&choice.right, runner),
                    Some(false) => Configs::empty(),
                    None => Configs::either([
                        self.when_choice(self.configs(&choice.right, runner), &choice.left, true),
                        self.when_choice(Configs::empty(), &choice.left, false),
                    ]),
                }
            }
            Expression::CallExpression(call) => {
                if let Some(arguments) = self.merged_arguments(call, runner) {
                    let read = arguments
                        .iter()
                        .map(|argument| match argument.as_expression() {
                            Some(value) => self.configs(value, runner),
                            None => Configs::unread_part(Unread::at(argument.span())),
                        });
                    return self.merged_configs(read.collect());
                }
                match self.called_value(call) {
                    Some(value) => self.once(value, runner, Configs::unread(expression), || {
                        self.configs(value, runner)
                    }),
                    None => Configs::unread(expression),
                }
            }
            Expression::AwaitExpression(awaited) => self.configs(&awaited.argument, runner),
            value if self.sets_nothing(value) || self.is_runner_default(value) => Configs::empty(),
            // Only Vite and Vitest call an exported function.
            _ => match self.local_function(expression) {
                Some(function) if runner == Runner::Vitest => {
                    self.returned_configs(function, runner)
                }
                _ => Configs::unread(expression),
            },
        }
    }

    /// `undefined`, `null`, `true`, and `false`, as in `ci ? { retry: 2 } : undefined`.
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
        if let Some(span) = object.properties.iter().find_map(|entry| match entry {
            ObjectPropertyKind::MethodProperty(method)
                if method.kind != ObjectMethodKind::Method =>
            {
                Some(method.key.span())
            }
            ObjectPropertyKind::ObjectProperty(prop)
                if property_key_name(&prop.key).as_deref() == Some("__proto__") =>
            {
                Some(prop.key.span())
            }
            _ => None,
        }) {
            return Configs::unread_part(Unread::at(span));
        }
        let id = object.span.start;
        let mut parts = Vec::new();
        for entries in object.properties.chunk_by(|left, right| {
            let alone = |entry| {
                matches!(entry, &ObjectPropertyKind::SpreadProperty(_))
                    || computed_key(entry).is_some()
            };
            !alone(left) && !alone(right)
        }) {
            let source = match entries {
                [ObjectPropertyKind::SpreadProperty(spread)] => {
                    parts.push(self.spread_configs(&spread.argument, id, runner));
                    continue;
                }
                // `[key]: 2` may set anything.
                [entry] => computed_key(entry).map_or(Source::Entries(entries), |key| {
                    Source::Unread(Unread::at(key))
                }),
                _ => Source::Entries(entries),
            };
            parts.push(Configs::layer(Layer {
                source,
                object: id,
                certain: true,
            }));
        }
        self.merged_configs(parts)
    }

    /// The configurations of `argument` as entries of the object `id`. A merge
    /// of several objects joins nested values, which a spread does not.
    fn spread_configs(
        &self,
        argument: &'ast Expression<'ast>,
        id: u32,
        runner: Runner,
    ) -> Configs<'ast> {
        // A function that is not called has no entries to spread.
        if self.local_function(argument).is_some() {
            return Configs::empty();
        }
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

    /// The `test` blocks that `config` has.
    pub(super) fn test_blocks(&self, config: &Config<'ast>, runner: Runner) -> Configs<'ast> {
        let name = "test";
        let parts = self.config_parts(config, name).into_iter().map(|part| {
            let read = match self.layer_property(&part.layer, name) {
                None => Configs::layer(part.layer),
                Some(ConfigProperty {
                    value: Some(value), ..
                }) => self.configs(value, runner).standing(Position::Test),
                Some(method) => Configs::unread_part(Unread::at(method.key_span)),
            };
            let read = if part.layer.certain {
                read
            } else {
                read.uncertain()
            };
            let kept = self.within_choices(read, &part.survival);
            if part.guards.is_empty() {
                return kept;
            }
            let skipped = part.guards.into_iter().map(|guard| {
                let empty = self.within_choices(Configs::empty(), &config.choices);
                self.when_choice(empty, guard.test, guard.taken)
            });
            Configs::either(std::iter::once(kept).chain(skipped))
        });
        self.merged_configs(parts.collect())
    }
}

/// The key of an entry whose name the file does not show.
fn computed_key(entry: &ObjectPropertyKind<'_>) -> Option<Span> {
    let key = match entry {
        ObjectPropertyKind::ObjectProperty(property) => &property.key,
        ObjectPropertyKind::MethodProperty(method) => &method.key,
        _ => return None,
    };
    property_key_name(key).is_none().then(|| key.span())
}
