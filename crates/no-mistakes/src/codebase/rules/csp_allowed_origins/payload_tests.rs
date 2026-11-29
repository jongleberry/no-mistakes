use super::findings::origins_from_payload;

#[test]
fn absent_payload_returns_empty_origins() {
    let origins = origins_from_payload(None);
    assert!(origins.refs.is_empty());
    assert!(origins.csp_strings.is_empty());
}

#[test]
#[should_panic(expected = "csp-allowed-origins file fact payload")]
fn wrong_payload_type_panics() {
    let wrong: Box<dyn std::any::Any + Send + Sync> = Box::new(0u8);
    let _ = origins_from_payload(Some(wrong.as_ref()));
}
