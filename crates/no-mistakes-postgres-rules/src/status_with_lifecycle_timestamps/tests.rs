use super::{compile_options, scan::is_scalar_timestamp, Options};

fn err(yaml: &str) -> String {
    let options: Options = serde_yaml::from_str(yaml).unwrap();
    compile_options(&options, None)
        .err()
        .expect("expected option error")
        .to_string()
}

#[test]
fn option_errors_name_the_field() {
    assert!(err("lifecycleVerbs: [sent]\n").contains("option schemaCatalogPath: required"));
    assert!(err("schemaCatalogPath: \" \"\n").contains("option schemaCatalogPath: required"));
    assert!(
        err("schemaCatalogPath: schema.json\n").contains("option statusColumns: must not be empty")
    );
    assert!(err("schemaCatalogPath: schema.json\nstatusColumns: []\n")
        .contains("option statusColumns: must not be empty"));
    assert!(err("schemaCatalogPath: schema.json\nstatusColumns: ['']\n")
        .contains("option statusColumns: empty string"));
    assert!(
        err("schemaCatalogPath: schema.json\nstatusColumns: [status, status]\n")
            .contains("option statusColumns: duplicate entry status")
    );
    assert!(
        err("schemaCatalogPath: schema.json\nstatusColumns: [status]\nlifecycleVerbs: ['']\n")
            .contains("option lifecycleVerbs: empty string")
    );
    assert!(err(
        "schemaCatalogPath: schema.json\nstatusColumns: [status]\nlifecycleVerbs: [sent, sent]\n"
    )
    .contains("option lifecycleVerbs: duplicate entry sent"));
    assert!(
        err("schemaCatalogPath: schema.json\nminLifecycleColumns: 0\n")
            .contains("option minLifecycleColumns: must be at least 1")
    );
    assert!(
        err("schemaCatalogPath: schema.json\nminLifecycleColumns: -1\n")
            .contains("option minLifecycleColumns: must be at least 1")
    );
    assert!(err(
        "schemaCatalogPath: schema.json\nstatusColumns: [status]\nallow:\n  - object: table:orders\n    reason: \" \"\n"
    )
    .contains("option allow: entry table:orders needs a reason"));
    assert!(
        err("schemaCatalogPath: schema.json\nstatusColumns: [status]\nallow:\n  - object: nope\n    reason: why\n")
            .contains("option allow: invalid object ref nope")
    );
    assert!(err(
        "schemaCatalogPath: schema.json\nstatusColumns: [status]\nallow:\n  - object: table:orders\n    reason: one\n  - object: table:orders\n    reason: two\n"
    )
    .contains("option allow: duplicate entry table:orders"));
}

#[test]
fn scalar_timestamp_classifier_handles_precision_zones_and_arrays() {
    for valid in [
        "timestamp",
        "timestamptz",
        "TIMESTAMP(6)",
        "timestamptz(3)",
        "timestamp(0) with time zone",
        "timestamp without time zone",
        "  timestamp (3)  with time zone ",
    ] {
        assert!(is_scalar_timestamp(valid), "{valid}");
    }
    for invalid in [
        "date",
        "text",
        "timestamptz[]",
        "timestamp[]",
        "timestamp()",
        "timestamp(abc)",
        "timestamp with local time zone",
    ] {
        assert!(!is_scalar_timestamp(invalid), "{invalid}");
    }
}
