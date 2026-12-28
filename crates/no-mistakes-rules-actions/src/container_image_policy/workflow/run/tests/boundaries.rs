// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::scan;

#[test]
fn shell_boundaries_preserve_only_proven_local_images() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/container-image-policy/shell-boundaries.yml"
    ));
    let report = scan(source);
    let actual = report
        .findings
        .iter()
        .map(|f| format!("{} {}", f.line, f.target.as_deref().unwrap()))
        .collect::<Vec<_>>()
        .join("\n");
    let expected = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/fixtures/container-image-policy/shell-boundaries.snap"
    ));
    assert_eq!(actual, expected.trim_end());
}
