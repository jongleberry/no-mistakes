use super::ReturnValue;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::test_flow::evaluate) enum NavCount {
    Exact(usize),
    Unbounded,
}

impl NavCount {
    pub(super) fn add(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(left), Self::Exact(right)) => Self::Exact(left.saturating_add(right)),
            _ => Self::Unbounded,
        }
    }

    pub(super) fn max(self, other: Self) -> Self {
        match (self, other) {
            (Self::Exact(left), Self::Exact(right)) => Self::Exact(left.max(right)),
            _ => Self::Unbounded,
        }
    }

    pub(super) fn exceeds(self, limit: usize) -> bool {
        match self {
            Self::Exact(count) => count > limit,
            Self::Unbounded => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PathCounts {
    pub continuing: Option<NavCount>,
    pub returned: Option<NavCount>,
}

impl PathCounts {
    pub(super) fn one(count: NavCount) -> Self {
        Self {
            continuing: Some(count),
            returned: None,
        }
    }

    pub(super) fn exit(count: NavCount) -> Self {
        Self {
            continuing: None,
            returned: Some(count),
        }
    }

    pub(super) fn max_any(self) -> NavCount {
        opt_max(self.continuing, self.returned).unwrap_or(NavCount::Exact(0))
    }

    pub(super) fn then(self, next: Self) -> Self {
        let Some(c) = self.continuing else {
            return self;
        };
        Self {
            continuing: next.continuing.map(|nc| c.add(nc)),
            returned: opt_max(self.returned, next.returned.map(|nr| c.add(nr))),
        }
    }

    pub(super) fn join(self, other: Self) -> Self {
        Self {
            continuing: opt_max(self.continuing, other.continuing),
            returned: opt_max(self.returned, other.returned),
        }
    }

    pub(super) fn loop_counts(self) -> Self {
        if self.continuing.is_some_and(|c| c != NavCount::Exact(0)) {
            Self {
                continuing: Some(NavCount::Unbounded),
                returned: self.returned.map(|_| NavCount::Unbounded),
            }
        } else {
            Self {
                continuing: Some(NavCount::Exact(0)),
                returned: self.returned,
            }
        }
    }
}

pub(super) fn opt_max(left: Option<NavCount>, right: Option<NavCount>) -> Option<NavCount> {
    match (left, right) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

#[derive(Clone)]
pub(super) struct BlockOutcome<'a> {
    pub counts: PathCounts,
    pub returned_value: ReturnValue<'a>,
}

impl<'a> BlockOutcome<'a> {
    pub(super) fn empty() -> Self {
        Self::one(NavCount::Exact(0))
    }

    pub(super) fn one(count: NavCount) -> Self {
        Self {
            counts: PathCounts::one(count),
            returned_value: ReturnValue::None,
        }
    }

    pub(super) fn exit(count: NavCount, returned_value: ReturnValue<'a>) -> Self {
        Self {
            counts: PathCounts::exit(count),
            returned_value,
        }
    }

    pub(super) fn then(self, next: Self) -> Self {
        if self.counts.continuing.is_none() {
            return self;
        }
        Self {
            counts: self.counts.then(next.counts),
            returned_value: self.returned_value.join(next.returned_value),
        }
    }

    pub(super) fn join(self, other: Self) -> Self {
        Self {
            counts: self.counts.join(other.counts),
            returned_value: self.returned_value.join(other.returned_value),
        }
    }

    pub(super) fn with_finally(self, fin: Self) -> Self {
        let fin_max = fin.counts.max_any();
        let returned_from_tc = self.counts.returned.map(|r| r.add(fin_max));
        let continuing_through_fin = self.counts.then(fin.counts);
        let returned_value = if fin.counts.continuing.is_none() {
            fin.returned_value
        } else {
            self.returned_value.join(fin.returned_value)
        };
        Self {
            counts: PathCounts {
                continuing: continuing_through_fin.continuing,
                returned: opt_max(returned_from_tc, continuing_through_fin.returned),
            },
            returned_value,
        }
    }
}

/// While following a declaration, the next statement runs after `prefix`
/// navigations. A sibling branch starts at the same prefix, but must not
/// erase a completed path if dispatch fails before returning its outcome.
#[derive(Clone, Copy)]
pub(super) struct Progress {
    pub prefix: NavCount,
    pub maximum: NavCount,
}

impl Progress {
    pub(super) fn empty() -> Self {
        Self {
            prefix: NavCount::Exact(0),
            maximum: NavCount::Exact(0),
        }
    }

    pub(super) fn record(&mut self, start: NavCount, paths: PathCounts) {
        self.maximum = self.maximum.max(start.add(paths.max_any()));
        self.prefix = start.add(paths.continuing.unwrap_or(NavCount::Exact(0)));
    }
}
