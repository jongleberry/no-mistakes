use no_mistakes_rule_kernel::diagnostics::InvocationObserver;
use no_mistakes_rule_kernel::diagnostics::{
    register_platform_hooks, DiagnosticsPlatformHooks, ResourceUsage,
};
use std::io;
use std::sync::Arc;

struct TestPlatformHooks;

impl DiagnosticsPlatformHooks for TestPlatformHooks {
    fn peak_rss_kib(&self) -> Option<u64> {
        None
    }

    fn sample_resource_usage(&self) -> Option<ResourceUsage> {
        None
    }

    fn duplicate_stderr(&self) -> io::Result<Box<dyn io::Write + Send>> {
        Ok(Box::new(io::sink()))
    }
}

static TEST_PLATFORM_HOOKS: TestPlatformHooks = TestPlatformHooks;

pub(crate) fn register() {
    register_platform_hooks(&TEST_PLATFORM_HOOKS);
}

pub(super) fn with_progress(verbose: bool, progress: bool) -> Arc<InvocationObserver> {
    register();
    InvocationObserver::with_progress(verbose, progress)
}
