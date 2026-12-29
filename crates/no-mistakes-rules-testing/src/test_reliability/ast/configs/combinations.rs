use super::super::Collector;
use super::choices::{Choice, Choices};
use super::condition::ChoicesFeasibility;
use super::layers::{Config, Layer};
use oxc_ast::ast::Expression;

/// How many configurations the choices of one config may combine to. Six
/// independent choices reach it. Past it, the layers are joined instead.
const MAX_CONFIGURATIONS: usize = 64;

pub(in super::super) enum RetryOverride {
    Absent,
    Proven,
    Uncertain,
}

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

    /// The configurations of several branches, of which one applies. Past the
    /// bound, their layers are joined.
    pub(super) fn either(branches: impl IntoIterator<Item = Self>) -> Self {
        let configs: Vec<_> = branches.into_iter().flat_map(|branch| branch.0).collect();
        if configs.len() > MAX_CONFIGURATIONS {
            return Self::joined_parts(vec![Self(configs)]);
        }
        Self(configs)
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

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn choices_feasible(&self, choices: &Choices<'ast>) -> bool {
        !matches!(
            self.choices_feasibility(choices),
            ChoicesFeasibility::Impossible
        )
    }

    pub(super) fn choices_compatible(&self, a: &Choices<'ast>, b: &Choices<'ast>) -> bool {
        self.choices_feasible(&a.and(b))
    }

    /// These configurations as the branch of `test` that is `taken`.
    pub(super) fn when_choice(
        &self,
        mut configs: Configs<'ast>,
        test: &'ast Expression<'ast>,
        taken: bool,
    ) -> Configs<'ast> {
        let choice = Choice::new(test, taken);
        for config in &mut configs.0 {
            config.choices.push(choice);
            config.choices.mark_conditional_config();
        }
        configs.0.retain(|c| self.choices_feasible(&c.choices));
        configs
    }

    /// These configurations as part of `parent`: the ones it leaves possible.
    pub(super) fn within_choices(
        &self,
        mut configs: Configs<'ast>,
        parent: &Choices<'ast>,
    ) -> Configs<'ast> {
        for config in &mut configs.0 {
            config.choices = parent.and(&config.choices);
        }
        configs.0.retain(|c| self.choices_feasible(&c.choices));
        configs
    }

    /// Every combination of the parts, where a later part goes over an earlier
    /// one. Past the bound, the layers of all parts are joined into one.
    pub(super) fn merged_configs(&self, parts: Vec<Configs<'ast>>) -> Configs<'ast> {
        let mut combined = Configs::empty();
        for part in &parts {
            let pairs = combined.0.len() * part.0.len();
            if pairs > MAX_CONFIGURATIONS && combined.0.len() > 1 && part.0.len() > 1 {
                return Configs::joined_parts(parts);
            }
            combined = Configs::either(combined.0.iter().map(|earlier| {
                Configs(
                    part.0
                        .iter()
                        .filter_map(|later| earlier.under(later, self))
                        .collect(),
                )
            }));
        }
        combined
    }

    /// Whether the configurations prove that `retry` is always set, never set,
    /// or neither. A readable literal key proves the setting even when its
    /// count cannot be verified; an unread part that may add or replace the key
    /// makes the override uncertain.
    pub(in super::super) fn retry_override(
        &mut self,
        configs: Configs<'ast>,
        choices: &Choices<'ast>,
    ) -> RetryOverride {
        let configs = self.within_choices(configs, choices);
        let mut absent = false;
        let mut proven = false;
        let mut uncertain = false;
        for config in &configs.0 {
            let settings: Vec<_> = self
                .config_settings(config, "retry")
                .into_iter()
                .filter(|setting| self.choices_feasible(&setting.choices))
                .collect();
            if !config.unread(self, "retry").is_empty()
                || settings.len() > 1
                || settings.iter().any(|setting| !setting.certain)
            {
                uncertain = true;
            } else if settings.is_empty() {
                absent = true;
            } else {
                proven = true;
            }
            for setting in settings {
                self.setting_retry(super::Runner::Bun, setting, None);
            }
        }
        if uncertain || (absent && proven) || (!absent && !proven) {
            RetryOverride::Uncertain
        } else if proven {
            RetryOverride::Proven
        } else {
            RetryOverride::Absent
        }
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
