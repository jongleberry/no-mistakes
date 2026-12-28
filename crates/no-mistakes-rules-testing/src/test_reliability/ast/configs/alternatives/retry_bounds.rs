use super::{Choices, Collector, Expression};

impl<'ast> Collector<'_, 'ast> {
    pub(in super::super::super) fn retry_count_under(
        &self,
        value: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
    ) -> RetryEval {
        self.config_retry_count(value, choices)
    }
}

pub(in super::super::super) enum RetryEval {
    Known(u64),
    Unverified,
    Unanalyzable,
}

#[derive(Default)]
pub(super) struct RetryBounds {
    proven: Option<Option<u64>>,
    uncertain: Option<Option<u64>>,
    exhausted: bool,
}

impl RetryBounds {
    pub(super) fn record(&mut self, value: Option<u64>, uncertain: bool) {
        let slot = if uncertain {
            &mut self.uncertain
        } else {
            &mut self.proven
        };
        *slot = Some(match (*slot, value) {
            (None, next) => next,
            (Some(None), _) | (_, None) => None,
            (Some(Some(a)), Some(b)) => Some(a.max(b)),
        });
    }

    pub(super) fn exhaust(&mut self) {
        self.exhausted = true;
    }

    pub(super) fn finish(self) -> RetryEval {
        if self.exhausted {
            return RetryEval::Unanalyzable;
        }
        if matches!(self.proven, Some(None)) {
            return RetryEval::Unverified;
        }
        if matches!(self.uncertain, Some(None)) {
            return RetryEval::Unanalyzable;
        }
        match (self.proven, self.uncertain) {
            (Some(Some(p)), Some(Some(u))) if u > p => RetryEval::Unanalyzable,
            (Some(Some(p)), _) => RetryEval::Known(p),
            (None, Some(Some(u))) if u > 0 => RetryEval::Unanalyzable,
            (None, Some(Some(_))) => RetryEval::Known(0),
            _ => RetryEval::Unverified,
        }
    }
}
