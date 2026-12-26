use super::super::ConfigProperty;
use super::choices::Choices;
use super::combinations::stacked;
use super::unread::Unread;
use oxc_ast::ast::ObjectPropertyKind;

#[derive(Clone, Copy)]
pub(super) enum Source<'ast> {
    /// The entries of an object literal between two of its spreads.
    Entries(&'ast [ObjectPropertyKind<'ast>]),
    /// A value that may set anything.
    Unread(Unread<'ast>),
    /// A mutation that invalidates `Some(prop)` or every property (`None`) on
    /// earlier layers of the same object.
    Invalidates(Option<&'ast str>),
}

impl Source<'_> {
    pub(super) fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Entries(entries), Self::Entries(known)) => std::ptr::eq(*entries, *known),
            (Self::Unread(unread), Self::Unread(known)) => {
                unread.span == known.span && unread.position == known.position
            }
            (Self::Invalidates(prop), Self::Invalidates(known)) => prop == known,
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

impl<'ast> Layer<'ast> {
    pub(super) fn property(&self, name: &str) -> Option<ConfigProperty<'ast>> {
        match self.source {
            Source::Entries(entries) => super::super::entry(entries, name),
            Source::Unread(_) | Source::Invalidates(_) => None,
        }
    }
}

/// A value that a configuration sets.
pub(super) struct Setting<'ast> {
    pub(super) property: ConfigProperty<'ast>,
    /// False when a choice in joined layers may set another value.
    pub(super) certain: bool,
}

/// One configuration that a config can evaluate to: its parts in order. A
/// later one wins.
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
            if let Source::Invalidates(target) = layer.source {
                if target.is_none_or(|prop| prop == name) {
                    break;
                }
                continue;
            }
            if let Some(mut property) = layer.property(name) {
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

    /// The parts that cannot be read and may set `name`.
    pub(super) fn unread(&self, name: &str) -> Vec<Unread<'ast>> {
        let layers = self.layers.iter().rev();
        layers
            .take_while(|layer| !layer.certain || layer.property(name).is_none())
            .filter_map(|layer| match layer.source {
                Source::Unread(unread) => Some(unread),
                Source::Entries(_) | Source::Invalidates(_) => None,
            })
            .collect()
    }

    /// The parts that `name` is merged from, in order: what sets it, and what
    /// cannot be read.
    pub(super) fn parts(&self, name: &str) -> Vec<Layer<'ast>> {
        let mut replaced = Vec::new();
        let mut parts: Vec<_> = self
            .layers
            .iter()
            .rev()
            .filter(|layer| {
                if let Source::Invalidates(target) = layer.source {
                    if target.is_none_or(|prop| prop == name) && layer.certain {
                        replaced.push(layer.object);
                    }
                    return false;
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
        parts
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
    pub(super) fn under(&self, later: &Self) -> Option<Self> {
        self.choices.allow(&later.choices).then(|| Self {
            layers: stacked([self.layers.as_slice(), &later.layers].concat()),
            choices: self.choices.and(&later.choices),
        })
    }
}
