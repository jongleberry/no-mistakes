use super::OpaqueRunnerProjects;

#[test]
fn stores_typed_payload_while_preserving_config_equality_and_debug() {
    let empty = OpaqueRunnerProjects::default();
    assert_eq!(empty.get::<u32>(), None);

    let mut populated = empty.clone();
    populated.set(42_u32);
    assert_eq!(populated.get::<u32>(), Some(&42));
    assert_eq!(populated.get::<String>(), None);
    assert_eq!(empty, populated);
    assert_eq!(format!("{populated:?}"), "RunnerProjects");
}
