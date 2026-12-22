//! One idea of "this local carries the leftovers", fed by each language's walk
//! over the statements of a chunk loop.
use crate::native_retry::Path;
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, PartialOrd, Eq, Ord)]
pub(crate) enum Carry {
    No,
    // Something was computed from the leftovers; whether it holds them is unproven.
    Maybe,
    Yes,
}

#[derive(Default)]
pub(crate) struct Carriers {
    yes: BTreeSet<String>,
    maybe: BTreeSet<String>,
}

impl Carriers {
    pub(crate) fn new(seed: &str) -> Self {
        let mut carriers = Self::default();
        carriers.add(seed, Carry::Yes);
        carriers
    }

    pub(crate) fn of(&self, id: &str) -> Carry {
        if self.yes.contains(id) {
            Carry::Yes
        } else if self.maybe.contains(id) {
            Carry::Maybe
        } else {
            Carry::No
        }
    }

    // A write on every path replaces what the target held. A carrier that
    // reads itself on the right keeps carrying.
    pub(crate) fn assign(&mut self, target: &str, value: Carry, itself: bool, sure: bool) {
        let kept = itself && self.of(target) == Carry::Yes;
        if sure {
            self.yes.remove(target);
            self.maybe.remove(target);
        }
        self.add(target, if kept { Carry::Yes } else { value });
    }

    pub(crate) fn add(&mut self, target: &str, value: Carry) {
        match value {
            Carry::Yes => self.yes.insert(target.to_owned()),
            Carry::Maybe => self.maybe.insert(target.to_owned()),
            Carry::No => false,
        };
    }
}

// Where the next chunk starts, given whether `pending` still carries them.
pub(crate) fn next_chunk(pending: Carry, after_loop: Path) -> Path {
    match pending {
        Carry::Yes => after_loop,
        Carry::Maybe => Path::Preserve,
        Carry::No => Path::Discard,
    }
}

// The same question for leftovers parked in a slot that the next failing chunk
// overwrites. `fed` says whether the slot reaches the next request.
pub(crate) fn next_slot(fed: Carry, read_before: bool, after_loop: Path) -> Path {
    match fed {
        Carry::Yes => after_loop,
        Carry::Maybe => Path::Preserve,
        Carry::No if read_before => Path::Preserve,
        // Returning the slot after the loop returns only the latest chunk.
        Carry::No if matches!(after_loop, Path::Return) => Path::Discard,
        Carry::No => after_loop,
    }
}
