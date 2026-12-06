use super::{
    merge, supplement_from_file, tests::fixture_root, CatalogSupplement, CatalogTreatment,
};
use crate::{test_support::FsSources, SchemaState};
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaCoverageCategory};

#[test]
fn skip_column_drift_retains_independent_columns_and_keys() {
    let root = fixture_root();
    let load = |name: &str| {
        let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
        SchemaState::from_named_files(&[(name, &facts)])
    };
    let migration = load("column-skip-migration.sql");
    let snapshot = crate::catalog::from_state::snapshot_from_state(
        &load("column-skip-database.sql"),
        Some("public"),
    );
    let result: CatalogSupplement = merge::merge(
        &migration,
        Some("public"),
        "column-skip-database.sql".to_string(),
        snapshot,
        Default::default(),
    )
    .unwrap();
    assert_eq!(result.conflicts.len(), 1);
    let skip = result.project(CatalogTreatment::Skip).unwrap();
    assert_eq!(skip.coverage(), crate::CatalogCoverage::Partial);
    let table = skip.table("entries").unwrap();
    assert_eq!(table.columns.len(), 1);
    assert_eq!(table.columns[0].name, "email");
    assert!(table.primary_key.is_none());
    assert_eq!(table.indexes.len(), 1);
    assert_eq!(table.indexes[0].name, "entries_email_key");
    let links = skip.table("entry_links").unwrap();
    assert_eq!(links.primary_key.as_deref(), Some(["id".into()].as_slice()));
    assert_eq!(links.foreign_keys.len(), 1);
    assert_eq!(links.foreign_keys[0].name, "entry_links_entry_email_fkey");
}

#[test]
fn omitted_columns_are_unknown_but_explicit_empty_inventory_is_evidence() {
    let root = fixture_root();
    let name = "column-inventory.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let load =
        |name| supplement_from_file(&state, Some("public"), &root, name, &FsSources).unwrap();
    let omitted = load("column-inventory-omitted.json");
    assert!(!omitted.has_complete_category(SchemaCoverageCategory::Columns));
    assert!(!omitted
        .conflicts
        .iter()
        .any(|conflict| conflict.category == Some(SchemaCoverageCategory::Columns)));
    let catalog = omitted.project(CatalogTreatment::Sql).unwrap();
    assert_eq!(catalog.table("entries").unwrap().columns[0].name, "id");
    let copied_statement = state
        .opaque_statements
        .iter()
        .find(|statement| {
            statement
                .target
                .as_ref()
                .is_some_and(|(_, name)| name == "copied")
                && statement
                    .categories
                    .contains(&SchemaCoverageCategory::Columns)
        })
        .expect("fixture must contain an opaque copied-column statement");
    assert!(!omitted.resolves_statement(copied_statement));

    let empty = load("column-inventory-empty.json");
    assert!(empty
        .conflicts
        .iter()
        .any(|conflict| conflict.object == "column:public.entries.id"
            && conflict.field == "presence"));
    assert!(empty.resolves_statement(copied_statement));
}

#[test]
fn observation_qualifies_nonpublic_relations_in_a_multischema_projection() {
    let root = fixture_root();
    let name = "review-scope.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let result = super::supplement_from_value(
        &state,
        None,
        serde_json::from_reader(std::fs::File::open(root.join("review-audit-scope.json")).unwrap())
            .unwrap(),
    )
    .unwrap();
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    assert!(catalog.relation("public.entries").is_some());
    let inherited = catalog.table("audit.inherited_entries").unwrap();
    assert_eq!(inherited.inherited_from, ["audit.entries"]);
    let child = catalog.table("audit.events_today").unwrap();
    assert_eq!(child.partition_of.as_deref(), Some("audit.events"));
    assert_eq!(child.foreign_keys[0].referenced_table, "audit.events");
    assert_eq!(catalog.views().next().unwrap().name, "audit.daily_events");
    assert_eq!(catalog.functions().count(), 1);
    assert!(!result.has_complete_category(SchemaCoverageCategory::Columns));
}

#[test]
fn dropped_tables_only_survive_in_the_database_projection() {
    let root = fixture_root();
    let migration = "dropped-tables.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(migration)).unwrap());
    let state = SchemaState::from_named_files(&[(migration, &facts)]);
    let result = supplement_from_file(
        &state,
        Some("public"),
        &root,
        "dropped-tables.json",
        &FsSources,
    )
    .unwrap();

    assert_eq!(result.conflicts.len(), 1);
    let conflict = &result.conflicts[0];
    assert_eq!(conflict.object, "table:public.retired");
    assert_eq!(conflict.field, "presence");
    assert_eq!(conflict.migration.file, migration);
    assert_eq!(conflict.migration.line, 2);
    for policy in [CatalogTreatment::Sql, CatalogTreatment::Skip] {
        let projected = result.project(policy).unwrap();
        assert!(projected.table("retired").is_none());
        assert!(projected.table("ephemeral").is_some());
        assert_eq!(
            projected.table("rebuilt").unwrap().columns[0].name,
            "new_id"
        );
    }
    assert!(result
        .project(CatalogTreatment::Database)
        .unwrap()
        .table("retired")
        .is_some());
}

#[test]
fn matching_expression_index_retains_observed_state_and_ordering_support() {
    let root = fixture_root();
    let name = "expression-index.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let result =
        supplement_from_file(&state, None, &root, "expression-index.json", &FsSources).unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    assert!(result.has_database_index_state("contacts"));
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    let index = catalog
        .table("contacts")
        .unwrap()
        .indexes
        .iter()
        .find(|index| index.name == "idx_contacts__account_email_lower")
        .unwrap();
    assert!(index.valid && index.ready && index.live);
    assert_eq!(index.keys[1].column, None);
    assert_eq!(index.keys[1].expression, "lower(email)");
    assert!(index.keys[1].ordering_supported);
}

#[test]
fn reconciles_generated_text_membership_check() {
    let root = fixture_root().join("../catalog-generation/all-rules");
    let name = "schema.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let result = supplement_from_file(
        &state,
        Some("catalog_demo"),
        &root,
        "schema.json",
        &FsSources,
    )
    .unwrap();
    assert!(
        !result.conflicts.iter().any(|conflict| {
            conflict.object == "constraint:catalog_demo.invoices.invoices_status_check"
        }),
        "{:?}",
        result.conflicts
    );
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    assert_eq!(
        catalog.table("invoices").unwrap().check_constraints[0].name,
        "invoices_status_check"
    );
}

#[test]
fn membership_checks_with_different_literals_casts_or_types_still_conflict() {
    let root = fixture_root();
    let name = "membership-drift.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let result =
        supplement_from_file(&state, None, &root, "membership-drift.json", &FsSources).unwrap();
    let conflicts: Vec<_> = result
        .conflicts
        .iter()
        .map(|conflict| conflict.object.as_str())
        .collect();
    assert_eq!(
        conflicts,
        [
            "constraint:public.entries.changed_cast",
            "constraint:public.entries.changed_literals",
            "constraint:public.entries.non_text_membership",
        ]
    );
}
