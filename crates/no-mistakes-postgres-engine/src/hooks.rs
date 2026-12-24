//! Inverted runtime hooks for `no-mistakes-postgres-engine`.

use std::sync::{Arc, OnceLock};

pub trait MetricsObserver: Send + Sync {
    fn increment(&self, metric: &'static str, amount: u64);
    fn verbose(&self) -> bool;
}

pub trait EngineHooks: Send + Sync {
    fn current_observer(&self) -> Option<Arc<dyn MetricsObserver>>;
}

static REGISTERED_HOOKS: OnceLock<&'static dyn EngineHooks> = OnceLock::new();

/// Register process-wide PostgreSQL engine hooks (first registration wins).
///
/// The `no-mistakes` crate registers hooks at load time. Standalone consumers
/// that rely on invocation metrics should register hooks before calling engine
/// entrypoints.
pub fn register_hooks(hooks: &'static dyn EngineHooks) {
    let _ = REGISTERED_HOOKS.set(hooks);
}

/// Return the active invocation metrics observer from registered hooks, if any.
pub fn current_observer() -> Option<Arc<dyn MetricsObserver>> {
    current_observer_with(REGISTERED_HOOKS.get().copied())
}

fn current_observer_with(hooks: Option<&dyn EngineHooks>) -> Option<Arc<dyn MetricsObserver>> {
    hooks.and_then(EngineHooks::current_observer)
}

#[cfg(test)]
pub(crate) mod test_observer;
#[cfg(test)]
mod tests;
