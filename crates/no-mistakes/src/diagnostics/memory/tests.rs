#[test]
fn memory_contract_delegates_peak_rss_to_platform_crate() {
    assert_eq!(
        super::peak_rss_kib().is_some(),
        no_mistakes_invocation::platform::process_usage::peak_rss_kib().is_some(),
    );
}
