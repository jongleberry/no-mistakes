use super::super::{Collector, ConfigProperty};
use super::choices::{Choice, Choices};
use super::combinations::stacked;
use super::condition::BranchOutcome;
use super::unread::Unread;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectPropertyKind};

mod resolve;

#[derive(Clone, Copy)]
pub(super) enum Source<'ast> {
    /// The entries of an object literal between two of its spreads.
    Entries(&'ast [ObjectPropertyKind<'ast>]),
    /// A value that may set anything.
    Unread(Unread<'ast>),
    /// An unconditional direct overwrite/delete that invalidates `prop` on
    /// earlier layers of the same object.
    Invalidates(&'ast str),
    /// A conditional overwrite/delete guarded by `Choice`.
    GuardedInvalidates(&'ast str, Choice<'ast>),
}

impl Source<'_> {
    pub(super) fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Entries(entries), Self::Entries(known)) => std::ptr::eq(*entries, *known),
            (Self::Unread(unread), Self::Unread(known)) => {
                unread.span == known.span && unread.position == known.position
            }
            (Self::Invalidates(prop), Self::Invalidates(known)) => prop == known,
            (Self::GuardedInvalidates(prop, a), Self::GuardedInvalidates(known, b)) => {
                prop == known && a.taken == b.taken && std::ptr::eq(a.test, b.test)
            }
            _ => false,
        }
    }
}

/// One part of a configuration.
#[derive(Clone, Copy)]
pub(super) struct Layer<'ast> {
    pub(super) source: Source<'ast>,
    /// The object literal that holds this part. Its parts replace a nested
    /// value of each other, where the arguments of `mergeConfig` merge it.
    pub(super) object: u32,
    /// False for a part of a choice in joined layers: it may not apply.
    pub(super) certain: bool,
}

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn layer_property(
        &self,
        layer: &Layer<'ast>,
        name: &str,
    ) -> Option<ConfigProperty<'ast>> {
        match layer.source {
            Source::Entries(entries) => self
                .read_constants
                .fn_cache
                .lookup_entry_property(entries, name),
            Source::Unread(_) | Source::Invalidates(_) | Source::GuardedInvalidates(..) => None,
        }
    }
}

/// A value that a configuration sets.
pub(super) struct Setting<'ast> {
    pub(super) property: ConfigProperty<'ast>,
    /// False when a choice in joined layers may set another value.
    pub(super) certain: bool,
    pub(super) choices: Choices<'ast>,
}

/// One configuration that a config can evaluate to: its parts in order. A
/// later one wins.
#[derive(Clone, Default)]
pub(super) struct Config<'ast> {
    pub(super) layers: Vec<Layer<'ast>>,
    pub(super) choices: Choices<'ast>,
}

impl<'ast> Config<'ast> {
    /// The parts that cannot be read and may set `name`.
    pub(super) fn unread(&self, collector: &Collector<'_, 'ast>, name: &str) -> Vec<Unread<'ast>> {
        let layers = self.layers.iter().rev();
        layers
            .take_while(|layer| !layer.certain || collector.layer_property(layer, name).is_none())
            .filter_map(|layer| match layer.source {
                Source::Unread(unread) => Some(unread),
                Source::Entries(_) | Source::Invalidates(_) | Source::GuardedInvalidates(..) => {
                    None
                }
            })
            .collect()
    }

    /// None also when joined layers give more than one name, or a feasible
    /// guarded invalidation may overwrite `name`: an exception for one name
    /// must not cover the settings of another.
    pub(super) fn project_name(&self, collector: &Collector<'_, 'ast>) -> Option<String> {
        let mut found: Vec<ConfigProperty<'ast>> = Vec::new();
        for layer in self.layers.iter().rev() {
            match layer.source {
                Source::Invalidates("name") => break,
                Source::GuardedInvalidates("name", guard) => {
                    let mut with_guard = self.choices.clone();
                    with_guard.push(guard);
                    if collector.choices_feasible(&with_guard) {
                        return None;
                    }
                    continue;
                }
                Source::Invalidates(_) | Source::GuardedInvalidates(..) => continue,
                Source::Entries(_) | Source::Unread(_) => {}
            }
            if let Some(property) = collector.layer_property(layer, "name") {
                found.push(property);
                if layer.certain {
                    break;
                }
            }
        }
        let mut names = found.into_iter().map(|property| {
            let value = collector.branch_under(property.value?, &self.choices);
            super::literal_name(value)
        });
        let first = names.next()??;
        names
            .all(|name| name.as_ref() == Some(&first))
            .then(|| first.into_owned())
    }

    /// This configuration with `later` on top, unless they belong to opposite
    /// branches of the same condition.
    pub(super) fn under(&self, later: &Self, collector: &Collector<'_, 'ast>) -> Option<Self> {
        let choices = self.choices.and(&later.choices);
        collector.choices_feasible(&choices).then(|| Self {
            layers: stacked([self.layers.as_slice(), &later.layers].concat()),
            choices,
        })
    }
}

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn branch_under(
        &self,
        mut value: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
    ) -> &'ast Expression<'ast> {
        while let Expression::ConditionalExpression(choice) = unwrap_ts_wrappers(value) {
            value = match self.compare_condition(&choice.test, choices) {
                BranchOutcome::Forced(true) => &choice.consequent,
                BranchOutcome::Forced(false) => &choice.alternate,
                _ => break,
            };
        }
        value
    }
}
