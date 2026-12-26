use no_mistakes_postgres_engine::{SchemaCatalog, SchemaState};
use no_mistakes_postgres_rules::relational_storage::{compile, evaluate, Compiled, Options};
use no_mistakes_postgres_sql::extract_migration_facts;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize)]
struct RuleDoc {
    rules: Vec<RuleEntry>,
}

#[derive(Deserialize)]
struct RuleEntry {
    message: Option<String>,
    options: serde_yaml::Value,
}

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

fn compile_config(name: &str) -> anyhow::Result<Compiled> {
    let raw = std::fs::read_to_string(config_path(name))?;
    let doc: RuleDoc = serde_yaml::from_str(&raw)?;
    let rule = &doc.rules[0];
    let mut raw_options = rule.options.clone();
    if name != "missing-path" && raw_options["schemaCatalogPath"].is_null() {
        raw_options["schemaCatalogPath"] = "schema.json".into();
    }
    let options: Options = serde_yaml::from_value(raw_options)?;
    compile(&options, rule.message.clone())
}

fn messages(name: &str, config: &str) -> Vec<String> {
    let compiled = compile_config(config).unwrap();
    let json = std::fs::read_to_string(fixture(name).join("schema.json")).unwrap();
    let catalog = SchemaCatalog::from_json(&json).unwrap();
    evaluate(&compiled, &catalog, "schema.json")
        .into_iter()
        .map(|finding| finding.message)
        .collect()
}

fn sql_messages(name: &str, config: &str) -> Vec<String> {
    let compiled = compile_config(config).unwrap();
    let ddl = std::fs::read_to_string(fixture(name).join("schema.sql")).unwrap();
    let mut migration = extract_migration_facts(&ddl);
    migration.set_path(PathBuf::from("schema.sql"));
    let state = SchemaState::from_named_files(&[("schema.sql", &migration)]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    evaluate(&compiled, &catalog, "schema.sql")
        .into_iter()
        .map(|finding| finding.message)
        .collect()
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
    let custom = messages("fail", "custom-message");
    assert_eq!(custom.len(), 7, "{custom:#?}");
    assert!(custom
        .iter()
        .all(|message| message.contains("store the reference in a child table")));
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
        "reviewed relational storage: schema.json: column:orders.note: column is jsonb",
        "reviewed relational storage: schema.json: column:orders.coupon_ids: column is a uuid[]",
    ] {
        assert!(
            messages.iter().any(|message| message.contains(expected)),
            "{expected}: {messages:#?}"
        );
    }
    assert!(messages
        .iter()
        .filter(|message| message.contains("stale postgres-relational-storage"))
        .all(|message| message
            .starts_with("reviewed relational storage: stale postgres-relational-storage ")));
    assert_eq!(messages.len(), 8, "{messages:#?}");
}

#[test]
fn mismatched_alias_is_separate_from_a_stale_alias_covered_by_opaque_ids() {
    let mismatch = messages("mismatch", "mismatch");
    assert!(mismatch
        .iter()
        .any(|message| message
            .starts_with("use a foreign key: schema.json: column:orders.owner_id: ")));
    assert!(mismatch.iter().any(|message| message
        .starts_with("use a foreign key: schema.json: column:orders.owner_id: ")
        && message.contains(
            "alias entry column:orders.owner_id is not a generated foreign-key or self-root alias"
        )));
    assert!(mismatch.iter().all(|message| !message.contains("stale")));
    let opaque = messages("opaque-alias", "opaque-alias");
    assert_eq!(opaque.len(), 1, "{opaque:#?}");
    assert!(opaque[0]
        .contains("stale postgres-relational-storage aliases entry: column:sessions.token"));
    assert!(!opaque[0].contains("identifier"));
    assert!(!opaque[0].contains("alias entry"));
}

#[test]
fn bad_configs_fail_during_option_parsing_or_compilation() {
    for (name, expected) in [
        ("missing-path", "schemaCatalogPath: required"),
        ("bad-reason", "needs a reason"),
        ("invalid-object", "expected column:<table>.<column>"),
        ("duplicate", "duplicate entry"),
        ("unknown-option", "unknown field"),
        ("empty-type", "expected a scalar type"),
        ("conflict-json-off", "cannot be set when checkJson is false"),
        (
            "conflict-shared-pk",
            "requires checkSharedPrimaryKeys: true",
        ),
        (
            "conflict-composite-pk",
            "requires checkCompositePrimaryKeys: true",
        ),
        (
            "conflict-generated-composite-keys",
            "checkGeneratedCompositePrimaryKeys: requires checkCompositePrimaryKeys: true",
        ),
        (
            "conflict-both-object-pattern",
            "cannot set both object and pattern",
        ),
        ("invalid-pattern-regex", "invalid regex"),
    ] {
        let error = compile_config(name).unwrap_err().to_string();
        assert!(error.contains(expected), "{name}: {error}");
    }
}

#[test]
fn coalesce_and_case_aliases_report_exact_missing_proofs() {
    let coalesce = sql_messages("coalesce-aliases", "coalesce-aliases");
    for quiet in [
        "valid_num_nonnulls.target_id",
        "valid_num_nulls.target_id",
        "valid_xor.target_id",
        "valid_or_branches.target_id",
    ] {
        assert!(
            coalesce.iter().all(|m| !m.contains(quiet)),
            "{quiet}: {coalesce:#?}"
        );
    }
    for expected in [
        "valid_num_nonnulls.unlisted_target_id",
        "no validated CHECK proves exactly one",
        "is not validated",
        "source column(s) orphan_id have no foreign key",
        "source column(s) orphan_a, orphan_b have no foreign key and no validated CHECK",
        "miss_unrecognized.target_id is not a generated foreign-key or self-root alias",
    ] {
        assert!(
            coalesce.iter().any(|m| m.contains(expected)),
            "{expected}: {coalesce:#?}"
        );
    }

    let case = sql_messages("case-aliases", "case-aliases");
    for quiet in [
        "valid_threads.root_id",
        "valid_omitted_else.root_id",
        "valid_is_not_null.root_id",
    ] {
        assert!(
            case.iter().all(|m| !m.contains(quiet)),
            "{quiet}: {case:#?}"
        );
    }
    for expected in [
        "valid_threads.unlisted_root_id",
        "parent_id has no validated self-reference foreign key to root_id",
        "self-reference foreign key from parent_id to root_id is not validated",
        "id is not the sole primary key",
        "miss_unrecognized_else.root_id is not a generated foreign-key or self-root alias",
    ] {
        assert!(
            case.iter().any(|m| m.contains(expected)),
            "{expected}: {case:#?}"
        );
    }
}

#[test]
fn shared_pks_name_patterns_pattern_exceptions_and_check_json_off() {
    assert!(sql_messages("shared-primary-keys", "catalog-migrations").is_empty());
    let shared = sql_messages("shared-primary-keys", "shared-primary-keys");
    assert_eq!(shared.len(), 4, "{shared:#?}");
    assert!(shared
        .iter()
        .any(|m| m.contains("column:profiles.id: column is a sole uuid primary key")));
    assert!(shared
        .iter()
        .any(|m| m.contains("column:unrecognized_defaults.id")));
    assert!(shared.iter().any(|m| m.contains(
        "stale postgres-relational-storage sharedPrimaryKeys entry: column:ordered_items.id"
    )));
    assert!(shared.iter().any(|m| m.contains(
        "stale postgres-relational-storage sharedPrimaryKeys entry: ^does_not_exist_.*\\.id$"
    )));

    let encoded = sql_messages("encoded-name-patterns", "encoded-name-patterns");
    assert_eq!(encoded.len(), 3, "{encoded:#?}");
    assert!(encoded
        .iter()
        .any(|m| m.contains("column:records.account_key: column is a text identifier")));
    assert!(encoded.iter().any(
        |m| m.contains("column:records.external_key: column is a character varying identifier")
    ));
    assert!(encoded.iter().any(|m| m
        .contains("stale postgres-relational-storage encodedIdNamePatterns entry: ^unused_id$")));

    let patterns = sql_messages("pattern-exceptions", "pattern-exceptions");
    assert_eq!(patterns.len(), 3, "{patterns:#?}");
    assert!(patterns
        .iter()
        .all(|m| m.contains("stale postgres-relational-storage")));

    let no_json = sql_messages("fail", "check-json-off");
    assert_eq!(no_json.len(), 5, "{no_json:#?}");
    assert!(no_json.iter().all(|m| !m.contains("opaqueJson")));
}

#[test]
fn composite_primary_keys_report_only_unbacked_identifier_members() {
    let off = sql_messages(
        "composite-primary-keys",
        "composite-primary-keys-default-off",
    );
    assert_eq!(off.len(), 2, "{off:#?}");
    let on = sql_messages("composite-primary-keys", "composite-primary-keys");
    let text = on.join("\n");
    for expected in [
        "column:composite_pk.left_id: column is a composite primary key member",
        "column:composite_pk.right_id: column is a composite primary key member",
        "column:post_likes.actor_id:",
        "column:audit_entries.id:",
        "column:unique_covered.account_id:",
        "compositePrimaryKeys entry: column:post_tags.post_id",
    ] {
        assert!(text.contains(expected), "{expected}: {on:#?}");
    }
    for quiet in [
        "column:events.id: column",
        "column:document_pins.",
        "column:random_members.",
        "column:external_pairs.source_id",
    ] {
        assert!(!text.contains(quiet), "{quiet}: {on:#?}");
    }
}

#[test]
fn generated_composite_members_need_a_foreign_key_only_when_opted_in() {
    let targets = |config: &str| -> Vec<String> {
        sql_messages("generated-composite-keys", config)
            .iter()
            .map(|message| message.split(": column is").next().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        targets("generated-composite-keys-off"),
        ["schema.sql: column:links.owner_id"]
    );
    assert_eq!(
        targets("generated-composite-keys"),
        [
            "schema.sql: column:events.id",
            "schema.sql: column:links.owner_id",
            "schema.sql: column:links.parent_id",
            "schema.sql: column:random_links.parent_id",
        ]
    );
    let mut reviewed = targets("generated-composite-keys-reviewed");
    reviewed.sort();
    assert_eq!(
        reviewed,
        [
            "schema.sql: column:links.owner_id",
            "schema.sql: column:links.parent_id",
            "stale postgres-relational-storage compositePrimaryKeys entry: column:backed_links.parent_id; nothing needs it, so remove the entry",
        ]
    );
}
