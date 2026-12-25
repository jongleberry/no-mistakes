use super::super::{literal_object, property, ConfigProperty};
use super::choices::{Choice, Choices};
use oxc_ast::ast::{Expression, ObjectExpression};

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

/// One configuration that a config can evaluate to: its objects in order. A
/// later one wins. Objects that cannot be read, such as an imported base, are
/// left out.
#[derive(Clone, Default)]
pub(super) struct Config<'ast> {
    pub(super) layers: Vec<Layer<'ast>>,
    pub(super) choices: Choices<'ast>,
}

impl<'ast> Config<'ast> {
    /// The values `name` can have here: at most one unless layers were joined.
    pub(super) fn settings(&self, name: &str) -> Vec<Setting<'ast>> {
        let mut found: Vec<Setting<'ast>> = Vec::new();
        for layer in self.layers.iter().rev() {
            if let Some(mut property) = property(layer.object, name) {
                property.value = property.value.map(|value| self.choices.branch(value));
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
            let value = property(layer.object, name)?.value?;
            let object = literal_object(self.choices.branch(value))?;
            Some(Layer { object, ..*layer })
        };
        Self {
            layers: self.layers.iter().filter_map(nested).collect(),
            choices: self.choices.clone(),
        }
    }

    /// None also when joined layers give more than one name: an exception for
    /// one of them must not cover the settings of another.
    pub(super) fn project_name(&self) -> Option<String> {
        let settings = self.settings("name").into_iter();
        let mut names = settings.map(|name| super::literal_name(name.property.value?));
        let first = names.next()??;
        names
            .all(|name| name.as_ref() == Some(&first))
            .then(|| first.into_owned())
    }

    /// This configuration with `later` on top, unless they belong to opposite
    /// branches of the same condition.
    fn under(&self, later: &Self) -> Option<Self> {
        self.choices.allow(&later.choices).then(|| Self {
            layers: stacked([self.layers.as_slice(), &later.layers].concat()),
            choices: self.choices.and(&later.choices),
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
            choices: Choices::default(),
        }])
    }

    /// The configurations of several branches, of which one applies. Past the
    /// bound, their layers are joined.
    pub(super) fn either(branches: impl IntoIterator<Item = Self>) -> Self {
        let configs: Vec<_> = branches.into_iter().flat_map(|branch| branch.0).collect();
        if configs.is_empty() {
            return Self::unread();
        }
        if configs.len() > MAX_CONFIGURATIONS {
            return Self::joined_parts(vec![Self(configs)]);
        }
        Self(configs)
    }

    /// These configurations as the branch of `test` that is `taken`.
    pub(super) fn when(mut self, test: &'ast Expression<'ast>, taken: bool) -> Self {
        let choice = Choice::new(test, taken);
        self.0.retain(|config| !config.choices.contradict(choice));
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
                return Self::joined_parts(parts);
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

    /// These configurations as part of `parent`: the ones it leaves possible.
    pub(super) fn within(mut self, parent: &Config<'ast>) -> Self {
        self.0
            .retain(|config| parent.choices.allow(&config.choices));
        for config in &mut self.0 {
            config.choices = parent.choices.and(&config.choices);
        }
        self
    }

    /// One configuration with the layers of all parts.
    fn joined_parts(parts: Vec<Self>) -> Self {
        Self(vec![Config {
            layers: stacked(parts.into_iter().flat_map(Self::joined).collect()),
            choices: Choices::default(),
        }])
    }

    /// The layers of every branch. They are certain only without a choice.
    fn joined(mut self) -> Vec<Layer<'ast>> {
        if self.0.len() == 1 {
            return self.0.remove(0).layers;
        }
        let layers = self.0.into_iter().flat_map(|config| config.layers);
        stacked(
            layers
                .map(|Layer { object, .. }| Layer {
                    object,
                    certain: false,
                })
                .collect(),
        )
    }
}

/// Leaves out an object that the same object replaces later, so that a config
/// which uses a constant many times keeps a short list. A certain layer stays
/// under an uncertain copy, because it clears what is below it.
fn stacked(layers: Vec<Layer<'_>>) -> Vec<Layer<'_>> {
    let mut kept: Vec<Layer<'_>> = Vec::new();
    for layer in layers.into_iter().rev() {
        let replaced = kept.iter().any(|later| {
            std::ptr::eq(later.object, layer.object) && (later.certain || !layer.certain)
        });
        if !replaced {
            kept.push(layer);
        }
    }
    kept.reverse();
    kept
}
