use std::any::Any;
use std::sync::Arc;

/// Type-erased per-request runner projects attached by the host.
///
/// Equality ignores the attached payload, so two configs compare by their declared settings.
#[doc(hidden)]
#[derive(Clone, Default)]
pub struct OpaqueRunnerProjects(Option<Arc<dyn Any + Send + Sync>>);

impl OpaqueRunnerProjects {
    pub fn set<T: Any + Send + Sync + 'static>(&mut self, value: T) {
        self.0 = Some(Arc::new(value));
    }

    pub fn get<T: Any + Send + Sync + 'static>(&self) -> Option<&T> {
        self.0.as_ref()?.downcast_ref::<T>()
    }
}

impl PartialEq for OpaqueRunnerProjects {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for OpaqueRunnerProjects {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("RunnerProjects")
    }
}

#[cfg(test)]
mod tests;
