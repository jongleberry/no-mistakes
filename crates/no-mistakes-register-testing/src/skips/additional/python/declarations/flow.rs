use ruff_text_size::TextSize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Outcome {
    Absent,
    Write(TextSize),
    Error,
}

#[derive(Clone, Default)]
pub(super) struct Flow<'a> {
    names: BTreeMap<&'a str, BTreeSet<Outcome>>,
}

pub(super) struct Binding {
    pub writes: BTreeSet<TextSize>,
    pub certain: bool,
}

impl<'a> Flow<'a> {
    pub(super) fn write(&mut self, name: &'a str, position: TextSize) {
        self.names
            .insert(name, BTreeSet::from([Outcome::Write(position)]));
    }

    pub(super) fn certain_write(&self, name: &str) -> bool {
        self.names.get(name).is_some_and(|outcomes| {
            !outcomes.is_empty()
                && outcomes
                    .iter()
                    .all(|outcome| matches!(outcome, Outcome::Write(_)))
        })
    }

    pub(super) fn delete(&mut self, name: &'a str) {
        let current = self
            .names
            .get(name)
            .cloned()
            .unwrap_or_else(|| BTreeSet::from([Outcome::Absent]));
        self.names.insert(
            name,
            current
                .into_iter()
                .map(|outcome| match outcome {
                    Outcome::Write(_) => Outcome::Absent,
                    Outcome::Absent | Outcome::Error => Outcome::Error,
                })
                .collect(),
        );
    }

    // A name missing from one side was not written on that path.
    pub(super) fn merge(&mut self, other: &Self) {
        let names: BTreeSet<_> = self
            .names
            .keys()
            .chain(other.names.keys())
            .copied()
            .collect();
        for name in names {
            let mut merged = BTreeSet::new();
            for side in [self.names.get(name), other.names.get(name)] {
                if let Some(outcomes) = side {
                    merged.extend(outcomes.iter().copied());
                } else {
                    merged.insert(Outcome::Absent);
                }
            }
            self.names.insert(name, merged);
        }
    }

    pub(super) fn finish(self) -> BTreeMap<&'a str, Binding> {
        self.names
            .into_iter()
            .map(|(name, outcomes)| {
                let writes = outcomes
                    .iter()
                    .filter_map(|outcome| match outcome {
                        Outcome::Write(position) => Some(*position),
                        Outcome::Absent | Outcome::Error => None,
                    })
                    .collect();
                let certain = !outcomes.is_empty()
                    && outcomes
                        .iter()
                        .all(|outcome| matches!(outcome, Outcome::Write(_)));
                (name, Binding { writes, certain })
            })
            .collect()
    }
}
