use crate::badge::Badge;

impl Badge {
    pub fn duplicate() -> Self {
        Self::new()
    }

    pub(crate) fn duplicate_internal() -> Self {
        #[allow(unused_imports)]
        use crate::other_badge::Badge;
        Self::internal_new()
    }
}
