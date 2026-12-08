use super::*;

#[test]
fn option_errors_name_the_field() {
    let cases = [
        (
            "requirements:\n  - column: updated_at\n    function: fn_touch_updated_at\n",
            "option schemaCatalogPath: required",
        ),
        (
            "schemaCatalogPath: schema.json\nrequirements:\n  - column: ' '\n    function: fn\n",
            "option column: required",
        ),
        (
            "schemaCatalogPath: schema.json\nrequirements:\n  - column: updated_at\n    function: ' '\n",
            "option function: required",
        ),
        (
            "schemaCatalogPath: schema.json\nrequirements:\n  - column: updated_at\n    function: fn\n    timing: whenever\n",
            "option timing: unknown value whenever",
        ),
        (
            "schemaCatalogPath: schema.json\nrequirements:\n  - column: updated_at\n    function: fn\n    events: []\n",
            "option events: must not be empty",
        ),
        (
            "schemaCatalogPath: schema.json\nrequirements:\n  - column: updated_at\n    function: fn\n    events: [merge]\n",
            "option events: unknown event merge",
        ),
        (
            "schemaCatalogPath: schema.json\nrequirements:\n  - column: updated_at\n    function: fn\n    events: [truncate]\n",
            "option forEachRow: truncate triggers are FOR EACH STATEMENT",
        ),
        (
            "schemaCatalogPath: schema.json\nallow:\n  - object: table:orders\n    reason: ' '\n",
            "option allow: entry table:orders needs a reason",
        ),
        (
            "schemaCatalogPath: schema.json\nallow:\n  - object: nope\n    reason: because\n",
            "option allow: invalid object ref nope",
        ),
        (
            "schemaCatalogPath: schema.json\nallow:\n  - object: table:orders\n    reason: one\n  - object: table:orders\n    reason: two\n",
            "option allow: duplicate entry table:orders",
        ),
    ];
    for (raw, expected) in cases {
        let options: Options = serde_yaml::from_str(raw).unwrap();
        let error = compile_options(&options).err().unwrap();
        assert!(
            error.to_string().contains(expected),
            "{expected} not in {error}"
        );
    }
}

#[test]
fn compile_normalizes_function_names_and_defaults_timing_events_and_granularity() {
    let options: Options = serde_yaml::from_str(
        "schemaCatalogPath: schema.json\nrequirements:\n  - column: updated_at\n    function: public.Fn_Touch\n",
    )
    .unwrap();
    let compiled = compile_options(&options).unwrap();
    assert_eq!(compiled.requirements.len(), 1);
    let requirement = &compiled.requirements[0];
    assert_eq!(requirement.column, "updated_at");
    assert_eq!(requirement.function, "fn_touch");
    assert_eq!(requirement.timing, TriggerTiming::Before);
    assert_eq!(requirement.events, vec![TriggerEvent::Update]);
    assert!(requirement.for_each_row);
    assert!(!requirement.allow_column_list);
}
