/// Whether an `include` list can match tests beyond its readable patterns.
/// Bundling the two flags prevents a copy or merge from dropping `runtime`.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(in crate::integration_tests::test_config) struct IncludeGap {
    /// `include` spreads an unread list or uses one that changes after read.
    pub(in crate::integration_tests::test_config) unread: bool,
    /// A runtime spread or computed entry can name tests outside readable globs.
    pub(in crate::integration_tests::test_config) runtime: bool,
}

impl IncludeGap {
    pub(in crate::integration_tests::test_config) fn from_list(
        unread: bool,
        runtime: bool,
    ) -> Self {
        Self { unread, runtime }
    }

    pub(in crate::integration_tests::test_config) fn merge(&mut self, other: Self) {
        self.unread |= other.unread;
        self.runtime |= other.runtime;
    }

    pub(in crate::integration_tests::test_config) fn inherit(
        mut self,
        parent: Self,
        inherits_include: bool,
    ) -> Self {
        if inherits_include {
            self.merge(parent);
        }
        self
    }
}
