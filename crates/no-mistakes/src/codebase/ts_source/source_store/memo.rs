use super::SourceStore;
use std::any::Any;
use std::sync::{Arc, Mutex};

pub(super) type Slot = Arc<Mutex<Option<Arc<dyn Any + Send + Sync>>>>;

impl SourceStore {
    /// Request-scoped memo for a derived value shared by consumers of one
    /// request. Concurrent callers of one key wait for a single computation.
    /// Only successes are kept, so a failing computation reruns and reports
    /// its own typed error.
    #[doc(hidden)]
    pub fn memoized_ok<T: Any + Send + Sync, E>(
        &self,
        key: &str,
        compute: impl FnOnce() -> Result<T, E>,
    ) -> Result<Arc<T>, E> {
        let slot = Arc::clone(self.memo.entry(key.to_owned()).or_default().value());
        let mut guard = slot.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(value) = guard
            .as_ref()
            .and_then(|v| Arc::clone(v).downcast::<T>().ok())
        {
            return Ok(value);
        }
        let value = Arc::new(compute()?);
        *guard = Some(value.clone());
        Ok(value)
    }
}
