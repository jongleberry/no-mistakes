use super::choices::{Choice, Choices};
use super::layers::{Config, Layer};
use oxc_ast::ast::Expression;

/// How many configurations the choices of one config may combine to. Six
/// independent choices reach it. Past it, the layers are joined instead.
const MAX_CONFIGURATIONS: usize = 64;

/// The configurations that a config can evaluate to, one for each branch of a
/// choice. None are left when every one needs opposite branches of a condition.
#[derive(Clone)]
pub(in super::super) struct Configs<'ast>(pub(super) Vec<Config<'ast>>);

impl<'ast> Configs<'ast> {
    /// One configuration that sets nothing.
    pub(super) fn empty() -> Self {
        Self(vec![Config::default()])
    }

    pub(super) fn layer(layer: Layer<'ast>) -> Self {
        Self(vec![Config {
            layers: vec![layer],
            choices: Choices::default(),
        }])
    }

    /// Whether both were read from the same parts, without a choice.
    pub(super) fn same(&self, other: &Self) -> bool {
        let ([config], [known]) = (self.0.as_slice(), other.0.as_slice()) else {
            return false;
        };
        let mut layers = config.layers.iter().zip(&known.layers);
        config.layers.len() == known.layers.len()
            && config.choices.is_empty()
            && known.choices.is_empty()
            && layers.all(|(layer, known)| layer.source.same(&known.source))
    }

    /// The configurations of several branches, of which one applies. Past the
    /// bound, their layers are joined.
    pub(super) fn either(branches: impl IntoIterator<Item = Self>) -> Self {
        let configs: Vec<_> = branches.into_iter().flat_map(|branch| branch.0).collect();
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
        let mut combined = Self::empty();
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
        stacked(
            self.uncertain()
                .0
                .into_iter()
                .flat_map(|config| config.layers)
                .collect(),
        )
    }

    /// These configurations as something that may not apply.
    pub(super) fn uncertain(mut self) -> Self {
        for layer in self.0.iter_mut().flat_map(|config| &mut config.layers) {
            layer.certain = false;
        }
        self
    }
}

/// Leaves out a layer that the same one replaces later, so that a config which
/// uses a constant many times keeps a short list. A certain layer stays under
/// an uncertain copy, because it clears what is below it.
pub(super) fn stacked(layers: Vec<Layer<'_>>) -> Vec<Layer<'_>> {
    let mut kept: Vec<Layer<'_>> = Vec::new();
    for layer in layers.into_iter().rev() {
        let replaced = kept.iter().any(|later| {
            later.source.same(&layer.source)
                && later.object == layer.object
                && (later.certain || !layer.certain)
        });
        if !replaced {
            kept.push(layer);
        }
    }
    kept.reverse();
    kept
}
