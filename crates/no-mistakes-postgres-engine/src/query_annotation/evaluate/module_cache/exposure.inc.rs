#[test]
fn reused_module_initializers_replay_record_exposure_in_each_alternative() {
    let values = module_record_exposure_values("query.mts");
    assert!(
        values
            .iter()
            .all(|value| !matches!(value, Value::Prefix(text, true, None) if text == "SELECT 1")),
        "the reused initializer's opaque exposure must not prove the imported record SQL: {}",
        values.iter().map(value_shape).collect::<Vec<_>>().join(";")
    );
    assert!(
        values
            .iter()
            .any(|value| matches!(value, Value::Aggregate(_) | Value::Unknown)),
        "the exposed record falls back to an unproven object read: {}",
        values.iter().map(value_shape).collect::<Vec<_>>().join(";")
    );

    let control = module_record_exposure_values("query-control.mts");
    assert!(
        control
            .iter()
            .any(|value| matches!(value, Value::Prefix(text, true, None) if text == "SELECT 1")),
        "an arm that does not load the module keeps the original record SQL"
    );
}
