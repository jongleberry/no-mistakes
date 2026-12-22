#[test]
fn coalesce_alias_checks_foreign_keys_and_one_target_check_shapes() {
    let mut table = bare(vec![
        column("id", "uuid"),
        column("topic_id", "uuid"),
        column("feed_id", "uuid"),
        with_expression(
            column("target_id", "uuid"),
            Some("COALESCE(topic_id, feed_id)"),
            None,
        ),
    ]);
    table.foreign_keys = vec![foreign_key(&["topic_id"]), foreign_key(&["feed_id"])];
    table.check_constraints = vec![CatalogCheck {
        name: "one_target".to_string(),
        definition: "CHECK (num_nonnulls(topic_id, feed_id) = 1)".to_string(),
        validated: true,
    }];
    assert_eq!(
        alias::check_alias(None, &table, "target_id"),
        alias::AliasCheck::Matched
    );

    table.check_constraints[0].definition =
        "CHECK ((1 = pg_catalog.num_nonnulls(feed_id, topic_id)) AND id IS NOT NULL)".to_string();
    assert_eq!(
        alias::check_alias(None, &table, "target_id"),
        alias::AliasCheck::Matched
    );

    table.check_constraints[0].validated = false;
    let alias::AliasCheck::Mismatch(Some(msg)) = alias::check_alias(None, &table, "target_id")
    else {
        panic!("expected specific mismatch");
    };
    assert!(msg.contains("not validated"), "{msg}");

    table.check_constraints[0].validated = true;
    table.check_constraints[0].definition =
        "CHECK (num_nonnulls(topic_id, feed_id) >= 1)".to_string();
    let alias::AliasCheck::Mismatch(Some(msg)) = alias::check_alias(None, &table, "target_id")
    else {
        panic!("expected specific mismatch");
    };
    assert!(msg.contains("no validated CHECK"), "{msg}");

    table.foreign_keys = vec![foreign_key(&["topic_id"])];
    table.check_constraints[0].definition =
        "CHECK (num_nonnulls(topic_id, feed_id) = 1)".to_string();
    let alias::AliasCheck::Mismatch(Some(msg)) = alias::check_alias(None, &table, "target_id")
    else {
        panic!("expected specific mismatch");
    };
    assert!(msg.contains("feed_id"), "{msg}");

    table.columns[3].generated_expression = Some("COALESCE(topic_id, topic_id)".to_string());
    assert_eq!(
        alias::check_alias(None, &table, "target_id"),
        alias::AliasCheck::Mismatch(None)
    );
    table.columns[3].generated_expression = Some("COALESCE(topic_id)".to_string());
    assert_eq!(
        alias::check_alias(None, &table, "target_id"),
        alias::AliasCheck::Mismatch(None)
    );
}

#[test]
fn case_self_root_alias_checks_validated_self_fk_and_sole_pk() {
    let mut table = bare(vec![
        column("id", "uuid"),
        column("parent_id", "uuid"),
        with_expression(
            column("root_id", "uuid"),
            Some("CASE WHEN parent_id IS NULL THEN id ELSE NULL END"),
            None,
        ),
    ]);
    table.foreign_keys = vec![CatalogForeignKey {
        name: "self_fk".to_string(),
        columns: vec!["parent_id".to_string()],
        referenced_table: "orders".to_string(),
        referenced_columns: vec!["root_id".to_string()],
        on_delete: "no action".to_string(),
        on_update: "no action".to_string(),
        validated: true,
        deferrable: false,
    }];
    assert_eq!(
        alias::check_alias(None, &table, "root_id"),
        alias::AliasCheck::Matched
    );

    table.foreign_keys[0].validated = false;
    let alias::AliasCheck::Mismatch(Some(msg)) = alias::check_alias(None, &table, "root_id")
    else {
        panic!("expected specific mismatch");
    };
    assert!(msg.contains("not validated"), "{msg}");

    table.foreign_keys[0].validated = true;
    table.primary_key = Some(vec!["tenant_id".to_string(), "id".to_string()]);
    let alias::AliasCheck::Mismatch(Some(msg)) = alias::check_alias(None, &table, "root_id")
    else {
        panic!("expected specific mismatch");
    };
    assert!(msg.contains("sole primary key"), "{msg}");
}

#[test]
fn uuid_generator_recognizes_identity_gen_random_uuid_and_uuidv7_only() {
    let mut col = column("id", "uuid");
    assert!(!super::alias_sql::has_uuid_generator(&col));
    col.default_expression = Some("gen_random_uuid()".to_string());
    assert!(super::alias_sql::has_uuid_generator(&col));
    col.default_expression = Some("pg_catalog.uuidv7()".to_string());
    assert!(super::alias_sql::has_uuid_generator(&col));
    col.default_expression = Some("uuidv7('1 second'::interval)".to_string());
    assert!(super::alias_sql::has_uuid_generator(&col));
    col.default_expression = Some("custom_uuid()".to_string());
    assert!(!super::alias_sql::has_uuid_generator(&col));
    col.default_expression = Some("gen_random_uuid(1)".to_string());
    assert!(!super::alias_sql::has_uuid_generator(&col));
    col.default_expression = None;
    col.identity = Some("a".to_string());
    assert!(super::alias_sql::has_uuid_generator(&col));
}
