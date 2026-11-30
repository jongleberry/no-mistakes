use super::{alias, builtins, compile, types, Options, TypeEntry, RULE_ID};
use crate::codebase::postgres::{
    CatalogCheck, CatalogColumn, CatalogForeignKey, CatalogTable, RelationKind,
};
use crate::config::v2::load_v2_config;
use std::collections::BTreeSet;
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-relational-storage/fixture")
        .join(name)
}

fn config_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-relational-storage/configs")
        .join(format!("{name}.yml"))
}

fn messages(name: &str, config: &str) -> Vec<String> {
    let root = fixture(name);
    let config = load_v2_config(&root, Some(&config_path(config))).unwrap();
    super::check_with_files(&root, &config, &[root.join("schema.json")])
        .unwrap()
        .into_iter()
        .map(|finding| finding.message)
        .collect()
}

fn column(name: &str, data_type: &str) -> CatalogColumn {
    CatalogColumn {
        name: name.to_string(),
        data_type: data_type.to_string(),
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
    assert!(types::classify("\"char\"", &empty, &empty, &empty).is_none());
    assert!(types::classify("aclitem", &empty, &empty, &empty).is_none());
    assert!(types::classify("aclitem[]", &empty, &empty, &empty).is_none());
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

#[test]
fn alias_shape_accepts_generated_foreign_keys_defaults_and_checks() {
    let mut generated = bare(vec![
        column("id", "uuid"),
        column("customer_id", "uuid"),
        with_expression(column("shadow_id", "uuid"), Some("customer_id"), None),
    ]);
    generated.foreign_keys = vec![foreign_key(&["customer_id"])];
    assert!(alias::alias_matches(&generated, "shadow_id"));

    let mut default = bare(vec![
        column("id", "uuid"),
        with_expression(column("copy_id", "uuid"), None, Some("(id)")),
    ]);
    default.primary_key = Some(vec!["id".to_string()]);
    assert!(alias::alias_matches(&default, "copy_id"));

    let mut checks = bare(vec![column("id", "uuid"), column("parent_id", "uuid")]);
    checks.check_constraints = vec![CatalogCheck {
        name: "orders_parent_id_check".to_string(),
        definition: "CHECK ((parent_id = id))".to_string(),
        validated: false,
    }];
    assert!(alias::alias_matches(&checks, "parent_id"));
    checks.check_constraints[0].definition = "CHECK((Parent_ID = ID))".to_string();
    assert!(alias::alias_matches(&checks, "parent_id"));
    checks.check_constraints[0].definition =
        "CHECK ((parent_id = id AND status = 'ok'))".to_string();
    assert!(alias::alias_matches(&checks, "parent_id"));
}

#[test]
fn alias_shape_rejects_calls_casts_negation_and_unparsed_checks() {
    let mut table = bare(vec![
        column("id", "uuid"),
        column("title", "text"),
        with_expression(column("owner_id", "uuid"), Some("now()"), None),
    ]);
    assert!(!alias::alias_matches(&table, "owner_id"));
    assert!(!alias::alias_matches(&table, "missing"));
    table.columns[2].generated_expression = Some("(parent_id)::uuid".to_string());
    assert!(!alias::alias_matches(&table, "owner_id"));
    table.columns[2].generated_expression = Some("lower(parent_id)".to_string());
    assert!(!alias::alias_matches(&table, "owner_id"));
    table.columns[2].generated_expression = Some("title".to_string());
    assert!(!alias::alias_matches(&table, "owner_id"));
    table.columns[2].generated_expression = Some("ID".to_string());
    assert!(alias::alias_matches(&table, "owner_id"));
    table.columns[2].generated_expression = None;
    table.check_constraints = vec![CatalogCheck {
        name: "not_a_check".to_string(),
        definition: "NOT (owner_id = id)".to_string(),
        validated: true,
    }];
    assert!(!alias::alias_matches(&table, "owner_id"));
    table.check_constraints[0].definition = "CHECK (((owner_id = id) = false))".to_string();
    assert!(!alias::alias_matches(&table, "owner_id"));
    table.check_constraints[0].definition = "CHECK ((owner_id = id OR status = 'ok'))".to_string();
    assert!(!alias::alias_matches(&table, "owner_id"));
    table.check_constraints[0].definition = "checkpoint ((owner_id = id))".to_string();
    assert!(!alias::alias_matches(&table, "owner_id"));
    table.check_constraints[0].definition = "not sql".to_string();
    assert!(!alias::alias_matches(&table, "owner_id"));
}

#[test]
fn catalog_key_names_match_exactly_and_unquoted_sql_folds() {
    assert!(alias::is_identity(&Some(" A ".to_string())));
    assert!(alias::is_identity(&Some("by default".to_string())));
    assert!(alias::is_identity(&Some("always".to_string())));
    assert!(!alias::is_identity(&Some("generated".to_string())));
    assert!(!alias::is_identity(&None));
    let mut table = bare(vec![
        column("id", "uuid"),
        column("ID", "uuid"),
        column("customer_id", "uuid"),
    ]);
    table.foreign_keys = vec![foreign_key(&["customer_id"])];
    assert!(alias::is_primary_key(&table, "id"));
    assert!(!alias::is_primary_key(&table, "ID"));
    assert!(alias::is_foreign_key(&table, "customer_id"));
    assert!(!alias::is_foreign_key(&table, "Customer_ID"));

    let mut copy = bare(vec![
        column("id", "uuid"),
        column("ID", "uuid"),
        with_expression(column("copy_id", "uuid"), Some("ID"), None),
    ]);
    assert!(alias::alias_matches(&copy, "copy_id"));
    copy.columns[2].generated_expression = Some("\"ID\"".to_string());
    assert!(!alias::alias_matches(&copy, "copy_id"));

    let mut quoted = bare(vec![
        column("ID", "uuid"),
        with_expression(column("copy_id", "uuid"), Some("\"ID\""), None),
    ]);
    quoted.primary_key = Some(vec!["ID".to_string()]);
    assert!(alias::alias_matches(&quoted, "copy_id"));
    quoted.columns[1].generated_expression = Some("id".to_string());
    assert!(!alias::alias_matches(&quoted, "copy_id"));
}

#[test]
fn multibyte_prefixes_do_not_panic() {
    let shape = types::type_shape("éééééé");
    assert_eq!(shape.element, "éééééé");
    assert_eq!(shape.depth, 0);
    assert_eq!(types::type_shape("PG_CATALOG.UUID").element, "uuid");
    let mut table = bare(vec![column("id", "uuid"), column("parent_id", "uuid")]);
    table.check_constraints = vec![CatalogCheck {
        name: "wide".to_string(),
        definition: "ééé ((parent_id = id))".to_string(),
        validated: true,
    }];
    assert!(!alias::alias_matches(&table, "parent_id"));
}

fn type_entry(type_name: &str, reason: &str) -> TypeEntry {
    TypeEntry {
        type_name: type_name.to_string(),
        reason: reason.to_string(),
    }
}

fn object_entry(object: &str, reason: &str) -> super::ObjectEntry {
    super::ObjectEntry {
        object: object.to_string(),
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
fn fail_catalog_reports_each_policy_and_keeps_keys_quiet() {
    let messages = messages("fail", "catalog");
    assert_eq!(messages.len(), 7, "{messages:#?}");
    for expected in [
        "column:orders.owner_id: column is a uuid identifier with no foreign key",
        "column:orders.coupon_ids: column is a uuid[] array",
        "column:orders.matrix_ids: column is a uuid[] array",
        "column:orders.note: column is jsonb and is not listed in opaqueJson",
        "column:orders.meta: column is json and is not listed in opaqueJson",
        "column:orders.kind: column type widget_kind is not a built-in",
        "column:orders.login: column type user_id is not a built-in",
    ] {
        assert!(
            messages.iter().any(|message| message.contains(expected)),
            "{expected}: {messages:#?}"
        );
    }
    for quiet in [
        "customer_id",
        "legacy_owner_id",
        "tenant_id",
        "member_id",
        "catalog_uuid",
        "title",
        "serial_key",
        "flag",
        "span",
        ".tags",
        ".id:",
    ] {
        assert!(
            messages.iter().all(|message| !message.contains(quiet)),
            "{quiet}: {messages:#?}"
        );
    }
}

#[test]
fn reviewed_catalog_is_silent_and_encoded_ids_change_only_login() {
    assert!(messages("pass", "pass").is_empty());
    let encoded = messages("fail", "encoded");
    assert_eq!(encoded.len(), 7, "{encoded:#?}");
    assert!(encoded
        .iter()
        .any(|message| message.contains("column:orders.login: column is a user_id identifier")));
    assert!(encoded
        .iter()
        .all(|message| !message.contains("column type user_id")));
}

#[test]
fn enums_keep_quoted_names_distinct_from_other_schemas() {
    let messages = messages("enums", "catalog");
    assert_eq!(messages.len(), 2, "{messages:#?}");
    let text = messages.join("\n");
    assert!(text.contains("column:orders.bare") && text.contains("column:orders.stripped"));
    assert!(!text.contains("column:orders.quoted") && !text.contains("column:orders.local"));
    assert!(!text.contains("column:orders.qualified") && !text.contains("column:orders.dotted"));
}

#[test]
fn stale_exceptions_keep_policy_text_and_name_the_list() {
    let messages = messages("stale", "stale");
    for expected in [
        "stale postgres-relational-storage opaqueIds entry: column:orders.missing",
        "stale postgres-relational-storage opaqueIds entry: column:orders.customer_id",
        "stale postgres-relational-storage opaqueIds entry: column:orders.id",
        "stale postgres-relational-storage opaqueIds entry: column:orders.coupon_ids",
        "stale postgres-relational-storage opaqueJson entry: column:orders.title",
        "stale postgres-relational-storage aliases entry: column:orders.customer_id",
        "column:orders.note: reviewed relational storage",
        "column:orders.coupon_ids: reviewed relational storage",
    ] {
        assert!(
            messages.iter().any(|message| message.contains(expected)),
            "{expected}: {messages:#?}"
        );
    }
    assert!(messages
        .iter()
        .filter(|message| message.contains("stale postgres-relational-storage"))
        .all(|message| !message.contains("reviewed relational storage")));
    assert_eq!(messages.len(), 8, "{messages:#?}");
}

#[test]
fn mismatched_alias_is_separate_from_a_stale_alias_covered_by_opaque_ids() {
    let mismatch = messages("mismatch", "mismatch");
    assert!(mismatch
        .iter()
        .any(|message| message.contains("column:orders.owner_id: use a foreign key")));
    assert!(mismatch.iter().any(|message| message.contains(
        "alias entry column:orders.owner_id is not a generated foreign-key or self-root alias"
    ) && !message.contains("use a foreign key")));
    assert!(mismatch.iter().all(|message| !message.contains("stale")));
    let opaque = messages("opaque-alias", "opaque-alias");
    assert_eq!(opaque.len(), 1, "{opaque:#?}");
    assert!(opaque[0]
        .contains("stale postgres-relational-storage aliases entry: column:sessions.token"));
    assert!(!opaque[0].contains("identifier"));
    assert!(!opaque[0].contains("alias entry"));
}

#[test]
fn ordering_catalogs_and_bad_configs_fail_before_a_report() {
    let ordering = fixture("ordering");
    let config = load_v2_config(&ordering, Some(&config_path("catalog"))).unwrap();
    let error = super::check_with_files(&ordering, &config, &[])
        .unwrap_err()
        .to_string();
    assert!(error.contains("ordering-only coverage"), "{error}");
    for (name, expected) in [
        ("missing-path", "schemaCatalogPath: required"),
        ("bad-reason", "needs a reason"),
        ("invalid-object", "expected column:<table>.<column>"),
        ("duplicate", "duplicate entry"),
        ("unknown-option", "unknown field"),
        ("empty-type", "expected a scalar type"),
    ] {
        let config = serde_yaml::from_str::<crate::config::v2::NoMistakesConfig>(
            &std::fs::read_to_string(config_path(name)).unwrap(),
        )
        .unwrap();
        let error = super::check_with_files(&fixture("fail"), &config, &[])
            .unwrap_err()
            .to_string();
        assert!(error.contains(expected), "{name}: {error}");
    }
}
