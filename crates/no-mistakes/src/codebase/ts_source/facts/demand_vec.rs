/// A vector whose contents may be omitted when no consumer demanded it.
///
/// The inner `Option` is private. `TsFileFacts::function_calls` and
/// `TsFileFacts::symbol_references` enforce the demand check in test and debug
/// builds; crate-internal `raw_slice` skips it and reads omitted as empty.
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

    #[cfg(any(test, feature = "test-instrumentation", feature = "test-support"))]
    #[doc(hidden)]
    pub fn as_mut_vec(&mut self) -> &mut Vec<T> {
        self.0.get_or_insert_with(Vec::new)
    }
}
