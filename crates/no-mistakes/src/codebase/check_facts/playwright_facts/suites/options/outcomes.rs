use super::SuiteOptions;
use std::collections::BTreeSet;

// Keep the possible results of a choice until its enclosing expression has
// consumed them. Empty objects, false and nullish values spread alike, but
// only the latter two can trigger a fallback.
#[derive(Ord, PartialOrd, Eq, PartialEq)]
enum Effect {
    Base(String),
    Inherit,
    False,
    Nullish,
    DynamicBase,
    Opaque,
    Replace,
}

use Effect::{Base, DynamicBase, False, Inherit, Nullish, Opaque, Replace};

#[derive(Default)]
pub(super) struct Outcomes(BTreeSet<Effect>);

impl From<SuiteOptions> for Outcomes {
    fn from(options: SuiteOptions) -> Self {
        let mut effects = BTreeSet::new();
        let effect = match options {
            SuiteOptions::Base(url) | SuiteOptions::InitialBase(url) => Base(url),
            SuiteOptions::Inherit => Inherit,
            SuiteOptions::False => False,
            SuiteOptions::Nullish => Nullish,
            SuiteOptions::UnknownBase => DynamicBase,
            SuiteOptions::Replace => Replace,
            SuiteOptions::Unreadable(urls) => {
                // The original value may survive a write, or it may be deleted.
                effects.extend(urls.into_iter().map(Base));
                effects.insert(Inherit);
                Opaque
            }
            _ => {
                effects.insert(Inherit);
                Opaque
            }
        };
        effects.insert(effect);
        Self(effects)
    }
}

impl Outcomes {
    pub(super) fn choose(&mut self, other: Self) {
        self.0.extend(other.0);
    }

    pub(super) fn take_fallback(&mut self, or: bool) -> bool {
        let nullish = self.0.remove(&Nullish);
        let falsy = or && self.0.remove(&False);
        nullish || falsy || self.0.contains(&Opaque)
    }

    fn can_inherit(&self) -> bool {
        self.0.contains(&Inherit) || self.0.contains(&False) || self.0.contains(&Nullish)
    }

    pub(super) fn spread(&mut self, mut next: Self) {
        // An omitted property preserves the previous result. An unconditional
        // base replaces all earlier bases, but cannot restore a replaced page.
        if self.0.len() == 1 && self.0.contains(&Replace) {
            return;
        }
        if !next.can_inherit() {
            self.0.retain(|effect| matches!(effect, Opaque | Replace));
        } else if self.0.is_empty() {
            self.0.insert(Inherit);
        }
        next.0
            .retain(|effect| !matches!(effect, Inherit | False | Nullish));
        self.choose(next);
    }

    pub(super) fn finish(self) -> SuiteOptions {
        if self.0.len() == 1 && self.0.contains(&Replace) {
            return SuiteOptions::Replace;
        }
        let inherit = self.can_inherit();
        let opaque = self.0.contains(&Opaque) || self.0.contains(&Replace);
        let dynamic = self.0.contains(&DynamicBase);
        let mut bases = Vec::new();
        for effect in self.0 {
            if let Base(url) = effect {
                bases.push(url);
            }
        }
        if bases.is_empty() {
            return if opaque {
                SuiteOptions::Unknown
            } else if dynamic {
                SuiteOptions::UnknownBase
            } else {
                SuiteOptions::Inherit
            };
        }
        if inherit || dynamic {
            SuiteOptions::OptionalBases(bases)
        } else if !opaque && bases.len() == 1 {
            SuiteOptions::Base(bases.remove(0))
        } else {
            SuiteOptions::Unreadable(bases)
        }
    }
}
