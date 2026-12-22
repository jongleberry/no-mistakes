use super::{alias, builtins, compile, types, ObjectEntry, Options, TypeEntry, RULE_ID};
use no_mistakes_postgres_engine::{
    CatalogCheck, CatalogColumn, CatalogForeignKey, CatalogTable, RelationKind,
};
use std::collections::BTreeSet;

fn column(name: &str, data_type: &str) -> CatalogColumn {
    CatalogColumn {
        name: name.to_string(),
        data_type: data_type.to_string(),
        authored_array_type: None,
        type_uncertainty: None,
        nullable: true,
        default_expression: None,
        generated: None,
        generated_expression: None,
        identity: None,
        comment: None,
        ordinal_position: 1,
    }
}

fn bare(columns: Vec<CatalogColumn>) -> CatalogTable {
    CatalogTable {
        name: "orders".to_string(),
        relation_kind: RelationKind::Table,
        partition_of: None,
        inherited_from: Vec::new(),
        comment: None,
        columns,
        primary_key: Some(vec!["id".to_string()]),
        foreign_keys: Vec::new(),
        check_constraints: Vec::new(),
        unique_constraints: Vec::new(),
        indexes: Vec::new(),
        triggers: Vec::new(),
        partition_key: None,
        omitted_partition_leaves: None,
    }
}

fn foreign_key(columns: &[&str]) -> CatalogForeignKey {
    CatalogForeignKey {
        name: "orders_fk".to_string(),
        columns: columns.iter().map(|name| (*name).to_string()).collect(),
        referenced_table: "customers".to_string(),
        referenced_columns: vec!["id".to_string()],
        on_delete: "no action".to_string(),
        on_update: "no action".to_string(),
        validated: false,
        deferrable: false,
    }
}

fn with_expression(
    mut column: CatalogColumn,
    generated: Option<&str>,
    default: Option<&str>,
) -> CatalogColumn {
    column.generated_expression = generated.map(str::to_string);
    column.default_expression = default.map(str::to_string);
    column
}

fn shape(data_type: &str) -> (String, u32) {
    let shape = types::type_shape(data_type);
    (shape.element, shape.depth)
}

#[test]
fn type_shape_normalizes_arrays_catalog_and_numeric_typmods() {
    assert_eq!(shape("  UUID[][] "), ("uuid".to_string(), 2));
    assert_eq!(shape("pg_catalog.UUID"), ("uuid".to_string(), 0));
    assert_eq!(
        shape("timestamp(3) with time zone"),
        ("timestamp with time zone".to_string(), 0)
    );
    assert_eq!(shape("numeric(10, 2)"), ("numeric".to_string(), 0));
    assert_eq!(shape("numeric(10,-2)"), ("numeric".to_string(), 0));
    assert_eq!(shape("numeric(10,)"), ("numeric(10,)".to_string(), 0));
    assert_eq!(shape("\"char\""), ("\"char\"".to_string(), 0));
    assert_eq!(shape("char"), ("char".to_string(), 0));
    assert_eq!(shape("character"), ("character".to_string(), 0));
    assert_ne!(shape("\"char\"").0, shape("char").0);
    assert_eq!(
        shape("interval day to hour"),
        ("interval day to hour".to_string(), 0)
    );
    assert_eq!(shape("intervals"), ("intervals".to_string(), 0));
    assert_eq!(shape("widget(kind)"), ("widget(kind)".to_string(), 0));
    assert_eq!(shape("  bit   varying  "), ("bit varying".to_string(), 0));
    assert_eq!(shape("\"A  B(2)\""), ("\"A  B(2)\"".to_string(), 0));
}

#[test]
fn builtins_stay_sorted_and_interval_prefixes_stay_narrow() {
    assert!(builtins::BUILTINS.windows(2).all(|pair| pair[0] < pair[1]));
    let empty = BTreeSet::new();
    for name in ["\"char\"", "aclitem", "aclitem[]", "jsonpath", "refcursor"] {
        assert!(types::classify(name, &empty, &empty, &empty).is_none());
    }
    assert!(types::classify("interval day to hour", &empty, &empty, &empty).is_none());
    assert!(matches!(
        types::classify("intervals", &empty, &empty, &empty),
        Some(types::Policy::Unknown(data_type)) if data_type == "intervals"
    ));
    assert!(matches!(
        types::classify("widget(kind)", &empty, &empty, &empty),
        Some(types::Policy::Unknown(_))
    ));
}

#[test]
fn classify_prefers_uuid_arrays_then_unknown_identifiers_and_json() {
    let allowed = BTreeSet::from(["citext".to_string()]);
    let encoded = BTreeSet::from(["user_id".to_string(), "jsonb".to_string()]);
    let enums = BTreeSet::from(["shared.badpriority".to_string(), "priority".to_string()]);
    assert!(matches!(
        types::classify("uuid[]", &allowed, &encoded, &enums),
        Some(types::Policy::UuidArray)
    ));
    assert!(matches!(
        types::classify("uuid[][]", &allowed, &encoded, &enums),
        Some(types::Policy::UuidArray)
    ));
    assert!(matches!(
        types::classify(" widget_kind ", &allowed, &encoded, &enums),
        Some(types::Policy::Unknown(data_type)) if data_type == "widget_kind"
    ));
    assert!(matches!(
        types::classify("uuid", &allowed, &encoded, &enums),
        Some(types::Policy::Identifier(name)) if name == "uuid"
    ));
    assert!(matches!(
        types::classify("user_id", &allowed, &encoded, &enums),
        Some(types::Policy::Identifier(name)) if name == "user_id"
    ));
    assert!(matches!(
        types::classify("jsonb", &allowed, &encoded, &enums),
        Some(types::Policy::Identifier(name)) if name == "jsonb"
    ));
    assert!(types::classify("citext", &allowed, &encoded, &enums).is_none());
    assert!(types::classify("priority", &allowed, &encoded, &enums).is_none());
    let quoted = BTreeSet::from(["shared.\"BadPriority\"".to_string()]);
    assert!(types::classify("shared.\"BadPriority\"", &allowed, &encoded, &enums).is_some());
    assert!(types::classify("shared.\"BadPriority\"", &allowed, &encoded, &quoted).is_none());
    assert!(types::classify("shared.badpriority", &allowed, &encoded, &quoted).is_some());
    assert!(types::classify("json[]", &allowed, &encoded, &enums).is_none());
    assert!(types::classify("user_id[]", &allowed, &encoded, &enums).is_none());
    assert!(matches!(
        types::classify("json", &allowed, &BTreeSet::new(), &enums),
        Some(types::Policy::Json(name)) if name == "json"
    ));
    assert!(!types::matches_enum("badpriority", &enums));
    assert!(!types::matches_enum("shared.\"badpriority\"", &enums));
    assert!(types::matches_enum("shared.badpriority", &enums));
    assert!(types::matches_enum("priority", &enums));
}

fn alias_matches(table: &CatalogTable, column: &str) -> bool {
    matches!(
        alias::check_alias(None, table, column),
        alias::AliasCheck::Matched
    )
}

include!("tests_aliases.rs");

include!("tests_complex_aliases.rs");

include!("tests_options.rs");
