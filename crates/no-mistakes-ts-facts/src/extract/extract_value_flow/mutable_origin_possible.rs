#[cfg(all(test, feature = "test-instrumentation"))]
use super::*;

// Consecutive arena leaves need no allocation. A gap switches to an inline
// Vec header so only the leaf buffer needs an allocation.
pub(super) enum PossibleOrigins {
    Consecutive(std::ops::Range<usize>),
    Sparse(Vec<usize>),
}

impl Default for PossibleOrigins {
    fn default() -> Self {
        #[cfg(all(test, feature = "test-instrumentation"))]
        if tests::legacy() {
            return Self::Sparse(Vec::new());
        }
        Self::Consecutive(0..0)
    }
}

impl PossibleOrigins {
    pub(super) fn push(&mut self, id: usize) {
        // Producers push arena[id] before this call, so id < arena.len() <=
        // usize::MAX. Check first even for unit callers; never wrap or drop a leaf.
        let next = id.checked_add(1).expect("arena leaf must have a successor");
        #[cfg(all(test, feature = "test-instrumentation"))]
        tests::record(0, 1);
        match self {
            Self::Sparse(values) => {
                #[cfg(all(test, feature = "test-instrumentation"))]
                let capacity = values.capacity();
                values.push(id);
                #[cfg(all(test, feature = "test-instrumentation"))]
                tests::record(4, usize::from(capacity != values.capacity()));
            }
            Self::Consecutive(range) if range.start == range.end => {
                *range = id..next;
                #[cfg(all(test, feature = "test-instrumentation"))]
                tests::record(1, 1);
            }
            Self::Consecutive(range) if id == range.end => {
                range.end = next;
                #[cfg(all(test, feature = "test-instrumentation"))]
                tests::record(2, 1);
            }
            Self::Consecutive(range) => {
                // Leave room for short sparse histories, as Vec::push does.
                let mut values = Vec::with_capacity((range.len() + 1).max(4));
                values.extend(range.clone());
                values.push(id);
                *self = Self::Sparse(values);
                #[cfg(all(test, feature = "test-instrumentation"))]
                {
                    tests::record(3, 1);
                    tests::record(4, 1);
                }
            }
        }
    }

    pub(super) fn before(&self, limit: usize) -> impl Iterator<Item = usize> + '_ {
        let (range, slice) = match self {
            Self::Sparse(values) => {
                let end = values.partition_point(|id| *id < limit);
                #[cfg(all(test, feature = "test-instrumentation"))]
                tests::record(7, usize::from(end > 0));
                (0..0, &values[..end])
            }
            Self::Consecutive(range) => {
                (range.start..range.end.min(limit).max(range.start), &[][..])
            }
        };
        #[cfg(all(test, feature = "test-instrumentation"))]
        {
            tests::record(5, 1);
            tests::record(6, range.len() + slice.len());
        }
        #[cfg(all(test, feature = "test-instrumentation"))]
        tests::prefix(limit, range.clone().chain(slice.iter().copied()));
        range.chain(slice.iter().copied())
    }
}
const _: () = assert!(size_of::<PossibleOrigins>() == size_of::<Vec<usize>>());
const _: () =
    assert!(std::mem::align_of::<PossibleOrigins>() == std::mem::align_of::<Vec<usize>>());
// Actual default compiler type checks; feature test layout includes counters.
#[cfg(not(feature = "test-instrumentation"))]
const _: () = assert!(size_of::<super::RootStates>() == 56);
#[cfg(all(test, feature = "test-instrumentation"))]
#[path = "mutable_origin_possible_tests.rs"]
mod tests;
