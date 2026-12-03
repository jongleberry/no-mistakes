use super::extract;

#[test]
fn bytes_arguments_keep_executor_facts_when_literal_capture_is_disabled() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/check-baseline/advisory-initial/src/opaque.py"
    ));
    let (calls_with_literals, captured) = extract(source, true).unwrap();
    let (calls_without_literals, omitted) = extract(source, false).unwrap();
    assert!(captured.values().any(|value| value.starts_with("bytes:")));
    assert!(omitted.is_empty());
    assert_eq!(calls_with_literals.len(), 5);
    assert_eq!(
        calls_with_literals
            .iter()
            .map(|call| call.execution_range)
            .collect::<Vec<_>>(),
        calls_without_literals
            .iter()
            .map(|call| call.execution_range)
            .collect::<Vec<_>>(),
    );
}
