use super::LeftoversSource;
use rustc_hash::FxHashSet;

// An absent outcome is unreachable. An empty set is reachable without proving absence.
type Outcome = Option<FxHashSet<LeftoversSource>>;

pub(in crate::ts) struct LeftoversGuard {
    pub(super) when_true: Outcome,
    pub(super) when_false: Outcome,
    may_change_leftovers: bool,
}

impl LeftoversGuard {
    pub(super) fn unknown(may_change_leftovers: bool) -> Self {
        Self {
            when_true: Some(FxHashSet::default()),
            when_false: Some(FxHashSet::default()),
            may_change_leftovers,
        }
    }

    pub(super) fn literal(value: bool) -> Self {
        Self {
            when_true: value.then(FxHashSet::default),
            when_false: (!value).then(FxHashSet::default),
            may_change_leftovers: false,
        }
    }

    pub(super) fn and(self, right: Self) -> Self {
        Self {
            when_false: alternatives(
                self.when_false,
                sequence(
                    self.when_true.clone(),
                    right.when_false,
                    right.may_change_leftovers,
                ),
            ),
            when_true: sequence(self.when_true, right.when_true, right.may_change_leftovers),
            may_change_leftovers: self.may_change_leftovers || right.may_change_leftovers,
        }
    }

    pub(super) fn or(self, right: Self) -> Self {
        Self {
            when_true: alternatives(
                self.when_true,
                sequence(
                    self.when_false.clone(),
                    right.when_true,
                    right.may_change_leftovers,
                ),
            ),
            when_false: sequence(
                self.when_false,
                right.when_false,
                right.may_change_leftovers,
            ),
            may_change_leftovers: self.may_change_leftovers || right.may_change_leftovers,
        }
    }
}

fn sequence(left: Outcome, right: Outcome, right_may_write: bool) -> Outcome {
    let mut left = left?;
    if right_may_write {
        // An unmodeled later effect could refill an absent field or replace its receiver.
        left.clear();
    }
    left.extend(right?);
    Some(left)
}

fn alternatives(left: Outcome, right: Outcome) -> Outcome {
    match (left, right) {
        (Some(mut left), Some(right)) => {
            left.retain(|source| right.contains(source));
            Some(left)
        }
        (outcome, None) | (None, outcome) => outcome,
    }
}
