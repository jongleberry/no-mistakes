use super::super::{literal_object, property, ConfigProperty};
use oxc_ast::ast::{Expression, ObjectExpression};
use oxc_span::ContentEq;
use oxc_syntax::operator::UnaryOperator;

/// How many configurations the choices of one config may combine to. Six
/// independent choices reach it. Past it, the layers are joined instead.
const MAX_CONFIGURATIONS: usize = 64;

/// One object of a configuration.
#[derive(Clone, Copy)]
pub(super) struct Layer<'ast> {
    pub(super) object: &'ast ObjectExpression<'ast>,
    /// False for an object of a choice in joined layers: it may not apply.
    pub(super) certain: bool,
}

/// A value that a configuration sets.
pub(super) struct Setting<'ast> {
    pub(super) property: ConfigProperty<'ast>,
    /// False when a choice in joined layers may set another value.
    pub(super) certain: bool,
}

/// The branch of a condition that a configuration belongs to.
#[derive(Clone, Copy)]
struct Choice<'ast> {
    test: &'ast Expression<'ast>,
    taken: bool,
}

/// One configuration that a config can evaluate to: its objects in order. A
/// later one wins. Objects that cannot be read, such as an imported base, are
/// left out.
#[derive(Clone, Default)]
pub(super) struct Config<'ast> {
    pub(super) layers: Vec<Layer<'ast>>,
    choices: Vec<Choice<'ast>>,
}

impl<'ast> Config<'ast> {
    /// The values `name` can have here: at most one unless layers were joined.
    pub(super) fn settings(&self, name: &str) -> Vec<Setting<'ast>> {
        let mut found: Vec<Setting<'ast>> = Vec::new();
        for layer in self.layers.iter().rev() {
            if let Some(property) = property(layer.object, name) {
                let certain = layer.certain && found.is_empty();
                found.push(Setting { property, certain });
                if layer.certain {
                    break;
                }
            }
        }
        found
    }

    /// The literal objects that the layers have under `name`.
    pub(super) fn nested(&self, name: &str) -> Self {
        let nested = |layer: &Layer<'ast>| {
            let object = literal_object(property(layer.object, name)?.value?)?;
            Some(Layer { object, ..*layer })
        };
        Self {
            layers: self.layers.iter().filter_map(nested).collect(),
            choices: self.choices.clone(),
        }
    }

    pub(super) fn project_name(&self) -> Option<String> {
        let mut layers = self.layers.iter().rev();
        let layer = layers.find(|layer| property(layer.object, "name").is_some())?;
        super::project_name(layer.object).map(std::borrow::Cow::into_owned)
    }

    fn contradicts(&self, choice: Choice<'ast>) -> bool {
        self.choices
            .iter()
            .any(|known| known.taken != choice.taken && known.test.content_eq(choice.test))
    }

    /// This configuration with `later` on top, unless they belong to opposite
    /// branches of the same condition.
    fn under(&self, later: &Self) -> Option<Self> {
        if later.choices.iter().any(|choice| self.contradicts(*choice)) {
            return None;
        }
        Some(Self {
            layers: [self.layers.as_slice(), &later.layers].concat(),
            choices: [self.choices.as_slice(), &later.choices].concat(),
        })
    }
}

/// Every configuration that a config can evaluate to, one for each branch of a
/// choice. Never empty: what cannot be read is a configuration without layers.
#[derive(Clone)]
pub(super) struct Configs<'ast>(pub(super) Vec<Config<'ast>>);

impl<'ast> Configs<'ast> {
    pub(super) fn unread() -> Self {
        Self(vec![Config::default()])
    }

    pub(super) fn object(object: &'ast ObjectExpression<'ast>) -> Self {
        Self(vec![Config {
            layers: vec![Layer {
                object,
                certain: true,
            }],
            choices: Vec::new(),
        }])
    }

    /// The configurations of several branches, of which one applies.
    pub(super) fn either(branches: impl IntoIterator<Item = Self>) -> Self {
        let configs: Vec<_> = branches.into_iter().flat_map(|branch| branch.0).collect();
        if configs.is_empty() {
            return Self::unread();
        }
        Self(configs)
    }

    /// These configurations as the branch of `test` that is `taken`.
    pub(super) fn when(mut self, test: &'ast Expression<'ast>, taken: bool) -> Self {
        let mut choice = Choice { test, taken };
        while let Expression::UnaryExpression(unary) = choice.test.get_inner_expression() {
            if unary.operator != UnaryOperator::LogicalNot {
                break;
            }
            choice = Choice {
                test: &unary.argument,
                taken: !choice.taken,
            };
        }
        choice.test = choice.test.get_inner_expression();
        self.0.retain(|config| !config.contradicts(choice));
        for config in &mut self.0 {
            config.choices.push(choice);
        }
        self
    }

    /// Every combination of the parts, where a later part goes over an earlier
    /// one. Past the bound, the layers of all parts are joined into one.
    pub(super) fn merged(parts: Vec<Self>) -> Self {
        let mut combined = Self::unread();
        for part in &parts {
            let pairs = combined.0.len() * part.0.len();
            if pairs > MAX_CONFIGURATIONS && combined.0.len() > 1 && part.0.len() > 1 {
                return Self(vec![Config {
                    layers: parts.into_iter().flat_map(Self::joined).collect(),
                    choices: Vec::new(),
                }]);
            }
            combined = Self::either(combined.0.iter().map(|earlier| {
                Self(
                    part.0
                        .iter()
                        .filter_map(|later| earlier.under(later))
                        .collect(),
                )
            }));
        }
        combined
    }

    /// The layers of every branch. They are certain only without a choice.
    fn joined(mut self) -> Vec<Layer<'ast>> {
        if self.0.len() == 1 {
            return self.0.remove(0).layers;
        }
        let mut layers: Vec<Layer<'ast>> = Vec::new();
        for Layer { object, .. } in self.0.into_iter().flat_map(|config| config.layers) {
            // The order says nothing between branches, so one of each is enough.
            if !layers
                .iter()
                .any(|known| std::ptr::eq(known.object, object))
            {
                layers.push(Layer {
                    object,
                    certain: false,
                });
            }
        }
        layers
    }
}
