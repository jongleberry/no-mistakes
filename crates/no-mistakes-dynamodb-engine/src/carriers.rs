//! Which locals of a chunk loop hold the leftovers, as each language's walk
//! over the statements before the retry loop sees them.
use crate::native_retry::{after, Exit, Path};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, PartialOrd, Eq, Ord)]
pub(crate) enum Carry {
    No,
    // Computed from the leftovers; whether it holds them is unproven.
    Maybe,
    Yes,
}

impl Carry {
    // Where the next chunk starts, given what `pending` holds by then.
    pub(crate) fn next_chunk(self, after_loop: Path) -> Path {
        match self {
            Self::Yes => after_loop,
            Self::Maybe => Path::Preserve,
            Self::No => after(false, Exit::Success),
        }
    }
}

pub(crate) struct Carriers(BTreeMap<String, Carry>);

impl Carriers {
    pub(crate) fn new(seed: &str) -> Self {
        Self(BTreeMap::from([(seed.to_owned(), Carry::Yes)]))
    }

    pub(crate) fn of(&self, id: &str) -> Carry {
        self.0.get(id).copied().unwrap_or(Carry::No)
    }

    pub(crate) fn add(&mut self, target: &str, value: Carry) {
        let value = value.max(self.of(target));
        self.0.insert(target.to_owned(), value);
    }

    // Only a write on every path drops what the target held. A carrier that
    // reads itself keeps carrying.
    pub(crate) fn assign(&mut self, target: &str, value: Carry, itself: bool, sure: bool) {
        let kept = itself && self.of(target) == Carry::Yes;
        if sure {
            self.0.remove(target);
        }
        self.add(target, if kept { Carry::Yes } else { value });
    }
}
