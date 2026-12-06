use std::io;
use std::sync::OnceLock;
use std::time::Duration;

#[cfg(test)]
pub(crate) mod test_support;
#[cfg(all(test, debug_assertions))]
mod tests;

#[derive(Clone, Copy)]
pub struct ResourceUsage {
    pub user: Duration,
    pub sys: Duration,
    pub peak_rss_kib: u64,
}

pub trait DiagnosticsPlatformHooks: Send + Sync {
    fn peak_rss_kib(&self) -> Option<u64>;

    fn sample_resource_usage(&self) -> Option<ResourceUsage>;

    fn duplicate_stderr(&self) -> io::Result<Box<dyn io::Write + Send>>;
}

static HOOKS: OnceLock<&'static dyn DiagnosticsPlatformHooks> = OnceLock::new();
static OBSERVER_INSTALL_HOOK: OnceLock<fn()> = OnceLock::new();

pub fn register_platform_hooks(hooks: &'static dyn DiagnosticsPlatformHooks) {
    let _ = HOOKS.set(hooks);
}

pub fn register_observer_install_hook(hook: fn()) {
    let _ = OBSERVER_INSTALL_HOOK.set(hook);
}

pub(crate) fn peak_rss_kib() -> Option<u64> {
    HOOKS.get().and_then(|hooks| hooks.peak_rss_kib())
}

pub(super) fn sample_resource_usage() -> Option<ResourceUsage> {
    HOOKS.get().and_then(|hooks| hooks.sample_resource_usage())
}

pub(super) fn duplicate_stderr() -> io::Result<Box<dyn io::Write + Send>> {
    match HOOKS.get() {
        Some(hooks) => hooks.duplicate_stderr(),
        None => Ok(Box::new(io::stderr())),
    }
}

pub(super) fn registered() -> bool {
    HOOKS.get().is_some()
}

pub(super) fn on_install() {
    if let Some(hook) = OBSERVER_INSTALL_HOOK.get() {
        hook();
    }
}
