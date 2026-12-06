#[test]
fn disabled_memory_diagnostics_never_sample_or_format() {
    assert_eq!(
        super::diagnostic(false, || panic!("disabled diagnostics sampled memory")),
        None
    );
    assert_eq!(
        super::diagnostic(true, || Some(42)).as_deref(),
        Some("[memory] peak_rss_kib: 42\n")
    );
    assert_eq!(super::diagnostic(true, || None), None);
}
