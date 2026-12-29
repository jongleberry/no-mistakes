use super::{unwrap_ts_wrappers, Choices, Collector, Expression, MAX_CONDITIONAL_BRANCHES};

impl<'ast> Collector<'_, 'ast> {
    pub(in super::super) fn config_retry_count(
        &self,
        value: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
        playwright: bool,
    ) -> RetryEval {
        let Some(uncertain) = self.enclosing_uncertainty(choices) else {
            return RetryEval::Known(0);
        };
        let mut bounds = RetryBounds::default();
        let mut budget = MAX_CONDITIONAL_BRANCHES;
        if playwright {
            if let Expression::ArrayExpression(list) = unwrap_ts_wrappers(self.resolve_const(value))
            {
                if self.reads_changed(value) {
                    bounds.record(None, uncertain.0);
                    return bounds.finish();
                }
                // No condition may match. Each matching rule supplies its own count.
                bounds.record(Some(0), uncertain.0);
                for element in &list.elements {
                    let count = element
                        .as_expression()
                        .filter(|entry| !self.reads_changed(entry))
                        .and_then(|entry| {
                            self.literal_property(self.resolve_const(entry), "count")
                        });
                    match count {
                        Some(count) => {
                            self.retry_walk(count, choices, uncertain, &mut budget, &mut bounds);
                        }
                        None => bounds.record(None, uncertain.0),
                    }
                }
                return bounds.finish();
            }
        }
        self.retry_walk(value, choices, uncertain, &mut budget, &mut bounds);
        bounds.finish()
    }

    pub(in super::super::super) fn retry_count_under(
        &self,
        value: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
    ) -> RetryEval {
        self.config_retry_count(value, choices, false)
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
