/// A vector whose contents may be omitted when no consumer demanded it.
///
/// The inner `Option` is private so callers cannot bypass the demand check
/// enforced in test and debug builds by `TsFileFacts::function_calls` and
/// `TsFileFacts::symbol_references`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemandVec<T>(Option<Vec<T>>);

impl<T> Default for DemandVec<T> {
    fn default() -> Self {
        Self(Some(Vec::new()))
    }
}

impl<T> From<Vec<T>> for DemandVec<T> {
    fn from(values: Vec<T>) -> Self {
        Self(Some(values))
    }
}

impl<T> DemandVec<T> {
    pub(crate) fn omitted() -> Self {
        Self(None)
    }

    pub(crate) fn is_present(&self) -> bool {
        self.0.is_some()
    }

    pub(crate) fn as_slice(&self, field: &str) -> &[T] {
        #[cfg(any(test, debug_assertions))]
        assert!(
            self.0.is_some(),
            "consumer read TsFileFacts::{field} without requesting TsFactPlan::{field}"
        );
        #[cfg(not(any(test, debug_assertions)))]
        let _ = field;
        self.0.as_deref().unwrap_or(&[])
    }

    pub(crate) fn raw_slice(&self) -> &[T] {
        self.0.as_deref().unwrap_or(&[])
    }

    pub(crate) fn into_vec(self) -> Vec<T> {
        self.0.unwrap_or_default()
    }

    #[cfg(any(test, feature = "test-instrumentation"))]
    pub(crate) fn as_mut_vec(&mut self) -> &mut Vec<T> {
        self.0.get_or_insert_with(Vec::new)
    }
}
