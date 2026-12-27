use super::super::super::Collector;
use super::super::choices::{Choice, Choices};
use super::super::unread::Place;
use super::{Config, Layer, Setting, Source};
use rustc_hash::FxHashMap;

pub(in super::super) struct ConfigPart<'ast> {
    pub(in super::super) layer: Layer<'ast>,
    pub(in super::super) survival: Choices<'ast>,
    pub(in super::super) guards: Vec<Choice<'ast>>,
}

fn survival_for<'ast>(base: &Choices<'ast>, guards: &[Choice<'ast>]) -> Choices<'ast> {
    let mut survival = base.clone();
    for guard in guards {
        survival.push(Choice {
            test: guard.test,
            taken: !guard.taken,
        });
    }
    survival
}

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
        let mut may_replace = false;
        for layer in config.layers.iter().rev() {
            match layer.source {
                Source::Invalidates(prop) if prop == name => break,
                Source::GuardedInvalidates(prop, guard) if prop == name => {
                    survival.push(Choice {
                        test: guard.test,
                        taken: !guard.taken,
                    });
                    if !self.choices_strictly_feasible(&survival) {
                        break;
                    }
                    continue;
                }
                Source::Invalidates(_) | Source::GuardedInvalidates(..) => continue,
                Source::Unread(unread) => {
                    may_replace |= !matches!(unread.place, Place::Write)
                        && matches!(name, "retry" | "retries");
                    continue;
                }
                Source::Entries(_) => {}
            }
            if let Some(property) = self.layer_property(layer, name) {
                let certain = layer.certain && found.is_empty() && !may_replace;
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

    /// The parts that `name` is merged from in `config`, scoping guarded
    /// invalidations and their survival choices to the affected object.
    pub(in super::super) fn config_parts(
        &self,
        config: &Config<'ast>,
        name: &str,
    ) -> Vec<ConfigPart<'ast>> {
        let mut replaced = Vec::new();
        let mut obj_guards: FxHashMap<u32, Vec<Choice<'ast>>> = FxHashMap::default();
        let mut parts = Vec::new();
        for layer in config.layers.iter().rev() {
            match layer.source {
                Source::Invalidates(prop) => {
                    if prop == name && layer.certain {
                        replaced.push(layer.object);
                    }
                    continue;
                }
                Source::GuardedInvalidates(prop, guard) => {
                    if prop == name && layer.certain {
                        let guards = obj_guards.entry(layer.object).or_default();
                        guards.push(guard);
                        let survival = survival_for(&config.choices, guards);
                        if !self.choices_strictly_feasible(&survival) {
                            replaced.push(layer.object);
                        }
                    }
                    continue;
                }
                Source::Entries(_) | Source::Unread(_) => {}
            }
            let sets = self.layer_property(layer, name).is_some();
            let kept = !replaced.contains(&layer.object);
            if sets && layer.certain {
                replaced.push(layer.object);
            }
            if kept && (sets || matches!(layer.source, Source::Unread(_))) {
                let guards = obj_guards.get(&layer.object).cloned().unwrap_or_default();
                let survival = survival_for(&config.choices, &guards);
                parts.push(ConfigPart {
                    layer: *layer,
                    survival,
                    guards,
                });
            }
        }
        parts.reverse();
        parts
    }
}
