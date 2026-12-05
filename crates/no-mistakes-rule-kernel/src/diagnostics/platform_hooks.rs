use std::io;
use std::sync::OnceLock;
use std::time::Duration;

#[derive(Clone, Copy)]
pub struct ResourceUsage {
    pub user: Duration,
    pub sys: Duration,
    pub peak_rss_kib: u64,
}

pub trait DiagnosticsPlatformHooks: Send + Sync {
    fn peak_rss_kib(&self) -> Option<u64> {
        None
    }

    fn sample_resource_usage(&self) -> Option<ResourceUsage> {
        None
    }

    fn duplicate_stderr(&self) -> io::Result<Box<dyn io::Write + Send>> {
        Ok(Box::new(io::stderr()))
    }

    fn on_install(&self) {}
}

static HOOKS: OnceLock<&'static dyn DiagnosticsPlatformHooks> = OnceLock::new();

pub fn register_platform_hooks(hooks: &'static dyn DiagnosticsPlatformHooks) {
    let _ = HOOKS.set(hooks);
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

pub(super) fn on_install() {
    if let Some(hooks) = HOOKS.get() {
        hooks.on_install();
    }
}
