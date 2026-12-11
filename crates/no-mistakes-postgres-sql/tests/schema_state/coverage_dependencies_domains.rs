#[test]
fn cascading_domain_and_extension_drops_invalidate_existing_relations() {
    let state = replay("cascading_domain_extension.sql");
    let domain = |name: &str| ("public".to_owned(), name.to_owned());
    assert!(!state.domains.contains_key(&domain("email_addr")));
    assert!(!state.domains.contains_key(&domain("disposable")));
    assert_eq!(state.domains.get(&domain("contingent_addr")), Some(&false));
    assert!(state
        .relation("public", "contingent_users")
        .unwrap()
        .columns[0]
        .type_uncertainty
        .is_some());
    assert!(!state.domains.contains_key(&domain("nested_addr")));
    assert!(!state
        .coverage("public", "users", Category::Columns)
        .unwrap()
        .is_proven());
    assert!(!state
        .coverage("public", "users", Category::Constraints)
        .unwrap()
        .is_proven());
    assert!(!state
        .coverage("public", "ext_items", Category::Columns)
        .unwrap()
        .is_proven());
    assert!(state.opaque_statements.iter().any(|item| item
        .reason
        .contains("cascading domain, extension, or routine drop")));
}

#[test]
fn dropping_parent_keeps_detached_partition_and_drops_attached_child() {
    let state = replay("drop_parent_after_detach.sql");
    assert!(state.relation("public", "partition_parent").is_none());
    assert!(state.relation("public", "attached_child").is_none());
    let detached = state.relation("public", "detached_child").unwrap();
    assert!(detached.partition_of.is_none());
    assert!(detached.coverage.all_proven());
}

#[test]
fn domain_argument_keeps_the_generated_column_cascade_binding() {
    let state = replay("domain_argument_cascade.sql");
    let table = state.relation("public", "items").unwrap();
    assert!(table.coverage.columns.is_proven());
    assert_eq!(table.columns.len(), 1);
    assert_eq!(table.columns[0].name, "id");
    assert!(state.functions.is_empty());
    assert!(state
        .relation("public", "unrelated")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn like_with_comments_keeps_explicit_comment_removal_on_the_template() {
    let state = replay("like_removed_comment.sql");
    let template = &state.relation("public", "template_items").unwrap().columns[0];
    let child = &state.relation("public", "child_items").unwrap().columns[0];
    assert!(template.comment.is_none());
    assert!(template.authored_comment_at().is_some());
    assert_eq!(child.name, "id");
    assert!(child.comment.is_none());
    assert!(child.authored_comment_at().is_none());
}

#[test]
fn domain_ddl_under_an_unknown_search_path_preserves_only_known_type_evidence() {
    let state = replay("domain_unknown_search_path.sql");
    assert!(!state
        .domains
        .contains_key(&("public".into(), "ambiguous_id".into())));
    let before_cascade = state.relation("public", "before_cascade").unwrap();
    assert!(before_cascade.columns[0].type_uncertainty.is_none());
    assert!(before_cascade.columns[1].type_uncertainty.is_none());
    assert!(!before_cascade.coverage.columns.is_proven());

    let after_cascade = state.relation("public", "after_cascade").unwrap();
    assert!(after_cascade
        .columns
        .iter()
        .all(|column| column.type_uncertainty.is_some()));
    let [create, drop, cascade] = state.opaque_statements.as_slice() else {
        panic!("expected three unknown search-path statements");
    };
    assert!(create.categories.is_empty());
    assert!(drop.categories.is_empty());
    assert_eq!(cascade.categories, Category::ALL);
    assert!(cascade.reason.contains("unknown search_path"));
}

#[test]
fn domain_cascades_keep_type_identity_and_remove_dependent_partition_trees() {
    let state = replay("domain_type_cascade_identity.sql");
    let key = |schema: &str, name: &str| (schema.to_owned(), name.to_owned());

    assert!(!state.domains.contains_key(&key("audit", "state")));
    assert!(state.enums.contains_key(&key("public", "state")));
    assert_eq!(
        state.domains.get(&key("public", "order_state")),
        Some(&true)
    );
    assert_eq!(
        state.relation("public", "orders").unwrap().columns[1].name,
        "state"
    );
    assert_eq!(
        state.relation("audit", "archives").unwrap().columns.len(),
        1
    );

    assert!(state.relation("public", "jobs").is_none());
    assert!(state.relation("public", "jobs_open").is_none());

    assert!(state.relation("public", "payload_v2").is_some());
    assert_eq!(
        state.domains.get(&key("public", "payload_domain")),
        Some(&true)
    );
    assert_eq!(
        state.relation("public", "logs").unwrap().columns[0].name,
        "body"
    );
}

#[test]
fn domain_cascades_drop_generated_columns_bound_to_removed_domains() {
    let state = replay("domain_type_cascade_identity.sql");
    let relation = state.relation("public", "payments").unwrap();
    assert!(relation.coverage.columns.is_proven());
    assert!(!relation.coverage.constraints.is_proven());
    let columns: Vec<_> = relation
        .columns
        .iter()
        .map(|column| column.name.as_str())
        .collect();
    assert_eq!(columns, ["amount", "audit_amount"]);
    let shadowed = state.relation("audit", "payments").unwrap();
    assert!(shadowed.coverage.columns.is_proven());
    assert_eq!(shadowed.columns[1].name, "checked");
}
