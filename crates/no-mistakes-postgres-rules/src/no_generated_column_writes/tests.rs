macro_rules! write_fixture {
    ($case:literal) => {
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/write-replay/", $case))
    };
}

#[test]
fn generated_message_shape() {
    let message = super::finding("src/q.ts", 4, "items", "created_at").message;
    assert!(message.contains("src/q.ts:4"));
    assert!(message.contains("items.created_at"));
    assert!(message.contains("source column"));
}
