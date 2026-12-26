include!("common/snippet.rs");

#[test]
fn reads() {
    assert_eq!(notes::raw(), "hello\n");
}

#[test]
fn reads_manifest_and_include() {
    let sample = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/sample.txt"));
    assert_eq!(sample, "sample\n");
    assert_eq!(included_value(), 2);
}

#[test]
fn reads_meadow_source() {
    let src = include_str!("../../meadow/src/shared.rs");
    assert!(!src.is_empty());
}
