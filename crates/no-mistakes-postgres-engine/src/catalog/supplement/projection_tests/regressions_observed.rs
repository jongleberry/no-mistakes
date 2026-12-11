use super::super::CatalogTreatment;
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaCoverageCategory, SchemaState};

#[test]
fn project_observed_and_skip_stay_complete_across_uncatalogued_tables() {
    let exact_facts = extract_migration_facts("CREATE TABLE accounts (id integer PRIMARY KEY);");
    let exact_state = SchemaState::from_named_files(&[("01.sql", &exact_facts)]);
    let exact_snap = crate::catalog::from_state::snapshot_from_state(&exact_state, Some("public"));
    let m = |st: &SchemaState, snap| {
        super::merge::merge(
            st,
            Some("public"),
            "c.json".into(),
            snap,
            Default::default(),
        )
        .unwrap()
    };
    assert!(m(&exact_state, exact_snap.clone())
        .project_observed()
        .is_none());

    let sql = r#"CREATE TABLE accounts (id integer PRIMARY KEY); CREATE TABLE invoices (id integer); CREATE TABLE "Invoices" (id integer); CREATE TABLE "invoice.items" (id integer); CREATE TABLE opaque AS SELECT id FROM invoices;"#;
    let state = SchemaState::from_named_files(&[("01.sql", &extract_migration_facts(sql))]);
    let res = m(&state, exact_snap.clone());
    assert!(!res
        .project(CatalogTreatment::Sql)
        .unwrap()
        .has_skipped_table("accounts"));
    let observed = res.project_observed().unwrap().unwrap();
    assert_eq!(observed.coverage(), crate::CatalogCoverage::Complete);
    assert!(observed.table("accounts").is_some() && observed.table("invoices").is_none());
    assert!(
        observed.has_skipped_table("invoices") && observed.has_skipped_table("public.invoices")
    );
    assert!(observed.has_skipped_table("\"Invoices\""));
    assert!(
        observed.has_skipped_table("public.\"invoice.items\"")
            && observed.has_skipped_table("\"invoice.items\"")
    );
    assert!(!observed.has_skipped_table("audit.\"invoice.items\""));
    assert!(
        !observed.has_skipped_table("audit.invoices") && !observed.has_skipped_table("accounts")
    );
    let quoted_only_sql =
        r#"CREATE TABLE accounts (id integer PRIMARY KEY); CREATE TABLE "Invoices" (id integer);"#;
    let quoted_only = m(
        &SchemaState::from_named_files(&[("01.sql", &extract_migration_facts(quoted_only_sql))]),
        exact_snap.clone(),
    )
    .project_observed()
    .unwrap()
    .unwrap();
    assert!(quoted_only.has_skipped_table("\"Invoices\""));
    assert!(!quoted_only.has_skipped_table("invoices"));
    assert!(res.has_complete_observed_category(SchemaCoverageCategory::Columns));
    assert!(res.has_complete_observed_index_state());
    assert_eq!(
        res.project(CatalogTreatment::Skip).unwrap().coverage(),
        crate::CatalogCoverage::Complete
    );
    assert!(res.has_complete_skip_category(SchemaCoverageCategory::Columns));
    assert!(res.has_complete_skip_index_state());

    let rename_sql = "CREATE TABLE accounts (id integer PRIMARY KEY); CREATE TABLE invoices (id integer); ALTER SCHEMA public RENAME TO archived;";
    let rename = m(
        &SchemaState::from_named_files(&[("01.sql", &extract_migration_facts(rename_sql))]),
        exact_snap.clone(),
    );
    assert!(!rename.has_complete_observed_category(SchemaCoverageCategory::Columns));
    assert!(!rename.has_complete_skip_category(SchemaCoverageCategory::Columns));

    let mut extra_snap = exact_snap.clone();
    extra_snap.tables.insert("extra".into(), Default::default());
    let extra = m(&state, extra_snap);
    assert!(!extra.has_complete_observed_category(SchemaCoverageCategory::Columns));
    assert!(!extra.has_complete_skip_category(SchemaCoverageCategory::Columns));

    let multi_sql = "CREATE TABLE public.accounts (id integer); CREATE TABLE audit.events (id integer PRIMARY KEY);";
    let multi = super::merge::merge(
        &SchemaState::from_named_files(&[("01.sql", &extract_migration_facts(multi_sql))]),
        None,
        "c.json".into(),
        exact_snap,
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        multi.project(CatalogTreatment::Skip).unwrap().coverage(),
        crate::CatalogCoverage::Complete
    );
    assert!(multi.has_complete_skip_category(SchemaCoverageCategory::Rls));
}

#[test]
fn database_projection_retains_observed_type_when_array_alias_is_uncertain() {
    let supplement = super::super::tests::load_public_fixture(
        "generated-array-type.sql",
        "generated-array-type.json",
    );
    let conflicts: Vec<_> = supplement
        .conflicts
        .iter()
        .map(|conflict| (conflict.object.as_str(), conflict.field))
        .collect();
    assert_eq!(
        conflicts,
        [
            ("column:public.accounts.impossible", "dataType"),
            ("column:public.accounts.overflow", "dataType"),
        ]
    );
    for (treatment, expected_type, expected_comment) in [
        (CatalogTreatment::Sql, "public._account_state", None),
        (
            CatalogTreatment::Database,
            "account_state[]",
            Some("Observed states"),
        ),
    ] {
        let catalog = supplement.project(treatment).unwrap();
        let column = &catalog.table("accounts").unwrap().columns[0];
        assert_eq!(column.data_type, expected_type);
        assert_eq!(column.comment.as_deref(), expected_comment);
    }
}

#[test]
fn observed_type_matching_uses_the_search_path_of_each_column_change() {
    let supplement = super::super::tests::load_public_fixture(
        "external-type-search-path.sql",
        "external-type-search-path.json",
    );
    let conflicts: Vec<_> = supplement
        .conflicts
        .iter()
        .map(|conflict| (conflict.object.as_str(), conflict.field))
        .collect();
    assert_eq!(
        conflicts,
        [
            (
                "column:public.accounts.different_default",
                "defaultExpression"
            ),
            (
                "column:public.accounts.missing_default",
                "defaultExpression"
            ),
            ("column:public.accounts.excluded", "dataType"),
            ("column:public.accounts.local_excluded", "dataType"),
        ]
    );
    let catalog = supplement.project(CatalogTreatment::Sql).unwrap();
    let columns = &catalog.table("accounts").unwrap().columns;
    assert_eq!(columns[0].data_type, "account_id");
    assert_eq!(columns[1].data_type, "public.account_id");
    assert_eq!(columns[2].data_type, "public.account_id");
    assert_eq!(columns[3].data_type, "account_id");
}

#[test]
fn catalog_can_fill_a_like_destination_comment_but_cannot_restore_the_template_comment() {
    let supplement = super::super::tests::load_public_fixture(
        "like-removed-comment.sql",
        "like-removed-comment.json",
    );
    let catalog = supplement.project(CatalogTreatment::Sql).unwrap();
    let child = &catalog.table("child_items").unwrap().columns[0];
    let template = &catalog.table("template_items").unwrap().columns[0];
    assert_eq!(child.comment.as_deref(), Some("Child description"));
    assert!(template.comment.is_none());
    assert_eq!(supplement.conflicts.len(), 1);
    assert_eq!(supplement.conflicts[0].field, "comment");
}
