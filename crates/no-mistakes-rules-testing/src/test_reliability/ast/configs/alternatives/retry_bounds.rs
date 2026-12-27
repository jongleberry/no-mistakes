use super::{literal_retry_count, unwrap_ts_wrappers, Choices, Collector, Expression};

impl<'ast> Collector<'_, 'ast> {
    pub(in super::super::super) fn retry_count_under(
        &self,
        value: &'ast Expression<'ast>,
        choices: &Choices<'ast>,
    ) -> RetryEval {
        self.config_retry_count(value, choices, false)
    }

    pub(super) fn vitest_count(&self, leaf: &'ast Expression<'ast>) -> Option<u64> {
        match leaf {
            Expression::Identifier(id)
                if id.name == "undefined" && self.bindings.symbol(id).is_none() =>
            {
                Some(0)
            }
            Expression::ObjectExpression(obj) => {
                let cache = &self.read_constants.fn_cache;
                if !cache.object_expr_safety(obj).plain_literal {
                    return None;
                }
                let count = cache
                    .lookup_entry_property(&obj.properties, "count")?
                    .value?;
                literal_retry_count(unwrap_ts_wrappers(self.resolve_const(count)))
            }
            _ => literal_retry_count(leaf),
        }
    }
}

pub(in super::super::super) enum RetryEval {
    Known(u64),
    Unverified,
    Unanalyzable,
}

#[derive(Default)]
pub(super) struct RetryBounds {
    pub(super) vitest: bool,
    proven: Option<Option<u64>>,
    uncertain: Option<Option<u64>>,
    exhausted: bool,
}

impl RetryBounds {
    pub(super) fn new(vitest: bool) -> Self {
        Self {
            vitest,
            ..Self::default()
        }
    }

    pub(super) fn record(&mut self, value: Option<u64>, uncertain: bool) {
        let slot = if uncertain {
            &mut self.uncertain
        } else {
            &mut self.proven
        };
        *slot = Some(match (*slot, value) {
            // An unreadable alternative cannot erase a reachable Vitest count.
            (Some(previous), next) if self.vitest && !uncertain => previous.max(next),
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
