use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::schema_state::{SchemaFunction, SchemaFunctionKey, SchemaProvenance};

#[test]
fn replayed_routine_serialization_retains_omittable_inputs() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-auxiliary-replay"),
        &["materialized-view-routine-signatures.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    for (schema, defaulted_inputs) in [("public", Some(1)), ("extensions", None)] {
        let original = &state.functions[&SchemaFunctionKey {
            schema: schema.into(),
            name: "is_active".into(),
            argument_types: vec!["integer".into()],
        }];
        let value = serde_json::to_value(original).unwrap();
        let defaulted_inputs = defaulted_inputs.map(serde_json::Value::from);
        assert_eq!(
            value.get("defaulted_inputs"),
            defaulted_inputs.as_ref(),
            "{schema}"
        );
        let decoded: SchemaFunction = serde_json::from_value(value).unwrap();
        let mut expected = original.clone();
        expected.provenance =
            SchemaProvenance::new(&original.provenance.file, original.provenance.line);
        assert_eq!(decoded, expected);
    }
}
