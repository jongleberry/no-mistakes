use super::super::super::Collector;
use super::super::choices::{Choice, Choices};
use super::super::condition::ChoicesFeasibility;
use super::{Config, Layer, Setting, Source};

impl<'ast> Collector<'_, 'ast> {
    /// The values `name` can have in `config`, dropping any layer behind an
    /// unconditional invalidation or a set of guarded invalidations that
    /// cannot all be skipped under `config.choices`.
    pub(in super::super) fn config_settings(
        &self,
        config: &Config<'ast>,
        name: &str,
    ) -> Vec<Setting<'ast>> {
        let mut found: Vec<Setting<'ast>> = Vec::new();
        let mut survival = config.choices.clone();
        for layer in config.layers.iter().rev() {
            match layer.source {
                Source::Invalidates(prop) if prop == name => break,
                Source::GuardedInvalidates(prop, guard) if prop == name => {
                    survival.push(Choice {
                        test: guard.test,
                        taken: !guard.taken,
                    });
                    if !matches!(
                        self.choices_feasibility(&survival),
                        ChoicesFeasibility::Feasible
                    ) {
                        break;
                    }
                    continue;
                }
                Source::Invalidates(_) | Source::GuardedInvalidates(..) => continue,
                Source::Entries(_) | Source::Unread(_) => {}
            }
            if let Some(property) = layer.property(name) {
                let certain = layer.certain && found.is_empty();
                found.push(Setting {
                    property,
                    certain,
                    choices: survival.clone(),
                });
                if layer.certain {
                    break;
                }
            }
        }
        found
    }

    /// The parts that `name` is merged from in `config`, plus the choices
    /// under which any earlier part survives guarded invalidations.
    pub(in super::super) fn config_parts(
        &self,
        config: &Config<'ast>,
        name: &str,
    ) -> (Vec<Layer<'ast>>, Choices<'ast>) {
        let mut replaced = Vec::new();
        let mut survival = config.choices.clone();
        let mut parts: Vec<_> = config
            .layers
            .iter()
            .rev()
            .filter(|layer| {
                match layer.source {
                    Source::Invalidates(prop) => {
                        if prop == name && layer.certain {
                            replaced.push(layer.object);
                        }
                        return false;
                    }
                    Source::GuardedInvalidates(prop, guard) => {
                        if prop == name && layer.certain {
                            survival.push(Choice {
                                test: guard.test,
                                taken: !guard.taken,
                            });
                            if !matches!(
                                self.choices_feasibility(&survival),
                                ChoicesFeasibility::Feasible
                            ) {
                                replaced.push(layer.object);
                            }
                        }
                        return false;
                    }
                    Source::Entries(_) | Source::Unread(_) => {}
                }
                let sets = layer.property(name).is_some();
                let kept = !replaced.contains(&layer.object);
                if sets && layer.certain {
                    replaced.push(layer.object);
                }
                kept && (sets || matches!(layer.source, Source::Unread(_)))
            })
            .copied()
            .collect();
        parts.reverse();
        (parts, survival)
    }
}
