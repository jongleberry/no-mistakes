fn type_entry(type_name: &str, reason: &str) -> TypeEntry {
    TypeEntry {
        type_name: type_name.to_string(),
        reason: reason.to_string(),
    }
}

fn object_entry(object: &str, reason: &str) -> ObjectEntry {
    ObjectEntry {
        object: Some(object.to_string()),
        pattern: None,
        reason: reason.to_string(),
    }
}

fn base_options() -> Options {
    Options {
        schema_catalog_path: "schema.json".to_string(),
        ..Options::default()
    }
}

#[test]
fn compile_rejects_scalar_reason_and_object_mistakes() {
    let missing = compile::compile(&Options::default(), None)
        .unwrap_err()
        .to_string();
    assert!(missing.contains(RULE_ID) && missing.contains("schemaCatalogPath: required"));
    let mut options = base_options();
    options.allowed_types = vec![type_entry("uuid[]", "arrays are not scalar")];
    assert!(compile::compile(&options, None)
        .unwrap_err()
        .to_string()
        .contains("allowedTypes: expected a scalar type, got uuid[]"));
    options.allowed_types = vec![type_entry("  ", "blank")];
    assert!(compile::compile(&options, None)
        .unwrap_err()
        .to_string()
        .contains("expected a scalar type"));
    options.allowed_types = vec![type_entry("citext", "  ")];
    assert!(compile::compile(&options, None)
        .unwrap_err()
        .to_string()
        .contains("needs a reason"));
    options.allowed_types = vec![type_entry("CIText", "one"), type_entry("citext", "two")];
    assert!(compile::compile(&options, None)
        .unwrap_err()
        .to_string()
        .contains("duplicate entry citext"));
    options.allowed_types.clear();
    options.aliases = vec![object_entry("orders.owner_id", "missing prefix")];
    assert!(compile::compile(&options, None)
        .unwrap_err()
        .to_string()
        .contains("expected column:<table>.<column>, got orders.owner_id"));
    options.aliases = vec![
        object_entry("column:orders.owner_id", "one"),
        object_entry("column:orders.owner_id", "two"),
    ];
    assert!(compile::compile(&options, None)
        .unwrap_err()
        .to_string()
        .contains("duplicate entry column:orders.owner_id"));
    options.aliases = vec![object_entry("column:orders.owner_id", "copy of the key")];
    options.encoded_id_types = vec![type_entry("citext", "encoded wins for identifiers")];
    options.allowed_types = vec![type_entry("citext", "extension type")];
    let compiled = compile::compile(&options, Some("  ".to_string())).unwrap();
    assert!(compiled.message.is_none());
    assert!(compiled.allowed.contains("citext"));
    assert!(compiled.encoded.contains("citext"));
    let compiled = compile::compile(&options, Some("use a foreign key".to_string())).unwrap();
    assert_eq!(compiled.message.as_deref(), Some("use a foreign key"));
}

#[test]
fn compile_rejects_conflicting_options_and_bad_patterns() {
    let mut options = base_options();
    options.check_json = false;
    options.opaque_json = vec![object_entry("column:orders.note", "conflict")];
    assert!(compile::compile(&options, None)
        .unwrap_err()
        .to_string()
        .contains("cannot be set when checkJson is false"));

    let mut options = base_options();
    options.shared_primary_keys = vec![object_entry("column:profiles.id", "conflict")];
    assert!(compile::compile(&options, None)
        .unwrap_err()
        .to_string()
        .contains("requires checkSharedPrimaryKeys: true"));

    let mut options = base_options();
    options.opaque_ids = vec![ObjectEntry {
        object: Some("column:orders.owner_id".to_string()),
        pattern: Some("^orders\\.owner_id$".to_string()),
        reason: "both set".to_string(),
    }];
    assert!(compile::compile(&options, None)
        .unwrap_err()
        .to_string()
        .contains("cannot set both object and pattern"));

    options.opaque_ids = vec![ObjectEntry {
        object: None,
        pattern: None,
        reason: "neither set".to_string(),
    }];
    assert!(compile::compile(&options, None)
        .unwrap_err()
        .to_string()
        .contains("must set either object or pattern"));

    options.opaque_ids = vec![ObjectEntry {
        object: None,
        pattern: Some("  ".to_string()),
        reason: "empty".to_string(),
    }];
    assert!(compile::compile(&options, None)
        .unwrap_err()
        .to_string()
        .contains("empty pattern"));

    options.opaque_ids = vec![ObjectEntry {
        object: None,
        pattern: Some("[bad".to_string()),
        reason: "bad regex".to_string(),
    }];
    assert!(compile::compile(&options, None)
        .unwrap_err()
        .to_string()
        .contains("invalid regex"));

    options.opaque_ids = vec![
        ObjectEntry {
            object: None,
            pattern: Some("\\.token$".to_string()),
            reason: "one".to_string(),
        },
        ObjectEntry {
            object: None,
            pattern: Some("\\.token$".to_string()),
            reason: "two".to_string(),
        },
    ];
    assert!(compile::compile(&options, None)
        .unwrap_err()
        .to_string()
        .contains("duplicate entry"));
}
