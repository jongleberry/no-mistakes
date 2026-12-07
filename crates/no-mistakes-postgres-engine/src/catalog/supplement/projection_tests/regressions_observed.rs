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
