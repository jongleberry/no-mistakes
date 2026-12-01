use super::SourceStore;
use std::any::Any;
use std::sync::Arc;

impl SourceStore {
    /// Request-scoped memo for a derived value shared by consumers of one
    /// request. Only successes are kept, so a failing computation reruns and
    /// reports its own typed error.
    #[doc(hidden)]
    pub fn memoized_ok<T: Any + Send + Sync, E>(
        &self,
        key: &str,
        compute: impl FnOnce() -> Result<T, E>,
    ) -> Result<Arc<T>, E> {
        if let Some(hit) = self.memo.get(key) {
            if let Ok(value) = Arc::clone(hit.value()).downcast::<T>() {
                return Ok(value);
            }
        }
        let value = Arc::new(compute()?);
        self.memo.insert(key.to_owned(), value.clone());
        Ok(value)
    }
}
