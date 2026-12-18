#[test]
fn pending_receiver_supports_external_struct_update() {
    use no_mistakes_postgres_engine::embedded::receiver_types::Pending;
    let pending = Pending {
        proven: [7].into(),
        ..Pending::default()
    };
    assert!(pending.proven.contains(&7));
}
