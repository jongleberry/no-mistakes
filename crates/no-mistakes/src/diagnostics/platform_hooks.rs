use super::{hooks, memory, resources_usage, stderr_dup, ts_facts_hooks};
use no_mistakes_rule_kernel::diagnostics::{
    register_observer_install_hook, register_platform_hooks, DiagnosticsPlatformHooks,
    ResourceUsage,
};
use std::io;

struct CoreDiagnosticsPlatformHooks;

impl DiagnosticsPlatformHooks for CoreDiagnosticsPlatformHooks {
    fn peak_rss_kib(&self) -> Option<u64> {
        memory::peak_rss_kib()
    }

    fn sample_resource_usage(&self) -> Option<ResourceUsage> {
        resources_usage::sample()
    }

    fn duplicate_stderr(&self) -> io::Result<Box<dyn io::Write + Send>> {
        stderr_dup::duplicate_stderr()
    }
}

fn install_observer_hooks() {
    ts_facts_hooks::ensure_registered();
    crate::ts_analysis_hooks::ensure_registered();
    crate::postgres_engine_hooks::ensure_registered();
    hooks::ensure_invocation_hooks_registered();
}

static PLATFORM_HOOKS: CoreDiagnosticsPlatformHooks = CoreDiagnosticsPlatformHooks;

pub(crate) fn ensure_registered() {
    register_platform_hooks(&PLATFORM_HOOKS);
    register_observer_install_hook(install_observer_hooks);
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod timeout_tests;
