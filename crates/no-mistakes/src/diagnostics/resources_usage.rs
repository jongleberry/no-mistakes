use no_mistakes_rule_kernel::diagnostics::ResourceUsage;

pub(super) fn sample() -> Option<ResourceUsage> {
    // no-mistakes-disable-next-line rust-no-inline-tests
    #[cfg(test)]
    tests::record_sample();
    no_mistakes_invocation::platform::process_usage::sample_process_usage().map(|usage| {
        ResourceUsage {
            user: usage.user,
            sys: usage.sys,
            peak_rss_kib: usage.peak_rss_kib,
        }
    })
}

#[cfg(test)]
pub(super) mod tests;
