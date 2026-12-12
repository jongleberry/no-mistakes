use super::{fixture_dir, load_sql_files, SchemaState};

#[test]
fn replays_column_constraint_and_partition_mutations() {
    let loaded = load_sql_files(&fixture_dir("ddl-alter-mutations"), &["1_alter.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    assert!(
        state.opaque_statements.is_empty(),
        "{:#?}",
        state.opaque_statements
    );
    assert!(state.relation("app_ddl", "inventory").is_none());
    let stock = state.relation("app_ddl", "stock").unwrap();
    assert!(!stock.coverage.columns.is_proven());
    assert!(stock.coverage.constraints.is_proven());
    assert!(stock.coverage.indexes.is_proven());
    let columns: Vec<_> = stock
        .columns
        .iter()
        .map(|column| column.name.as_str())
        .collect();
    assert_eq!(columns, ["id", "stock_code", "unit_cost"]);
    let cost = &stock.columns[2];
    assert_eq!(cost.data_type, "bigint");
    assert!(!cost.nullable);
    assert_eq!(cost.default_expression.as_deref(), Some("2"));
    let pk = stock.primary_key.as_ref().unwrap();
    assert_eq!(pk.name, "inventory_identity");
    assert_eq!(pk.provenance.line, 5);
    assert!(stock.unique_constraints.is_empty());
    assert_eq!(stock.check_constraints.len(), 1);
    assert!(stock.check_constraints["inventory_cost_check"]
        .definition
        .contains("unit_cost"));
    assert_eq!(
        stock.indexes.keys().map(String::as_str).collect::<Vec<_>>(),
        ["inventory_cost_expression", "inventory_identity",]
    );
    assert!(stock.indexes["inventory_cost_expression"].keys[0]
        .expression
        .contains("unit_cost"));
    assert_eq!(
        stock.indexes["inventory_cost_expression"]
            .predicate
            .as_deref(),
        Some("unit_cost > 0")
    );
    let shipments = state.relation("app_ddl", "shipments").unwrap();
    assert!(shipments.coverage.all_proven());
    assert!(shipments.foreign_keys.is_empty());
    let audit = state.relation("app_ddl", "audits").unwrap();
    let fk = &audit.foreign_keys["audits_inventory_id_fkey"];
    assert_eq!(fk.referenced_table, "stock");
    assert_eq!(fk.referenced_columns, ["id"]);

    let current = state.relation("app_ddl", "ledger_current").unwrap();
    assert!(current.coverage.all_proven());
    assert_eq!(
        current.partition_of,
        Some(("app_ddl".into(), "ledger".into()))
    );
    assert_eq!(current.indexes.len(), 1);
    let archived = state.relation("app_ddl", "ledger_archived").unwrap();
    assert!(archived.coverage.all_proven());
    assert_eq!(archived.partition_of, None);
    assert!(archived.indexes.contains_key("ledger_archived_day_idx"));
}

#[test]
fn promotes_existing_unique_indexes_and_renames_in_the_index_namespace() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-alter-mutations"),
        &["2_rename_indexes.sql"],
    );
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    assert!(
        state.opaque_statements.is_empty(),
        "{:#?}",
        state.opaque_statements
    );
    let relation = state.relation("app_index_ddl", "indexed").unwrap();
    assert!(relation.coverage.all_proven());
    assert!(!relation.columns[0].nullable);
    assert!(relation.columns[2].nullable);

    let pk = relation.primary_key.as_ref().unwrap();
    assert_eq!(pk.name, "Primary renamed");
    assert_eq!(pk.columns, ["id"]);
    assert_eq!(pk.provenance.line, 7);
    let pk_index = &relation.indexes[&pk.name];
    assert!(pk_index.primary && pk_index.constraint_backed);
    assert_eq!(pk_index.include_columns, ["payload"]);
    assert_eq!(pk_index.provenance.line, 5);
    assert_eq!(relation.unique_constraints["final_rev"].columns, ["rev"]);
    assert!(relation.indexes["final_rev"].constraint_backed);
    assert!(!relation.indexes["final_rev"].immediate);
    assert!(!relation.indexes["PK Candidate"].constraint_backed);
    assert!(!relation.indexes.contains_key("indexed_pk"));
    assert!(!relation.indexes.contains_key("candidate_rev"));
    let persistent = state
        .relation("app_index_ddl", "persistent_indexes")
        .unwrap();
    assert!(persistent.indexes.contains_key("shared_name"));
    assert!(!persistent.indexes.contains_key("temporary_name"));
}

#[test]
fn replays_partition_index_attachments_and_inherited_additions() {
    let fixtures = fixture_dir("ddl-alter-mutations");
    let files = load_sql_files(
        &fixtures,
        &["3_partition_attachments.sql", "4_incomplete_attachment.sql"],
    );
    let completed = SchemaState::from_named_files(&[(files[0].0.as_str(), &files[0].1)]);
    assert!(
        completed.opaque_statements.is_empty(),
        "{:#?}",
        completed.opaque_statements
    );
    let events = completed.relation("app_partition_ddl", "events").unwrap();
    assert!(events.coverage.all_proven());
    assert_eq!(events.indexes.len(), 4);
    for child_name in ["archived", "recent"] {
        let child = completed.relation("app_partition_ddl", child_name).unwrap();
        assert!(child.coverage.all_proven());
        assert_eq!(child.indexes.len(), 4);
        assert_eq!(child.primary_key.as_ref().unwrap().columns, ["id"]);
        assert!(!child.columns[0].nullable);
        assert_eq!(
            child.unique_constraints.values().next().unwrap().columns,
            ["id", "code"]
        );
        assert_eq!(
            child.foreign_keys.values().next().unwrap().referenced_table,
            "accounts"
        );
        assert_eq!(child.check_constraints["valid_code"].inheritance_count, 1);
        assert_eq!(child.columns[4].default_expression.as_deref(), Some("true"));
        let parents: std::collections::BTreeSet<_> = child
            .indexes
            .values()
            .map(|index| {
                let (schema, table, index) = index.partition_of.as_ref().unwrap();
                assert_eq!(
                    (schema.as_str(), table.as_str()),
                    ("app_partition_ddl", "events")
                );
                index.as_str()
            })
            .collect();
        assert_eq!(
            parents,
            std::collections::BTreeSet::from([
                "events_detail_idx",
                "events_id_code_key",
                "events_manual",
                "events_pkey",
            ])
        );
    }
    let archived = completed.relation("app_partition_ddl", "archived").unwrap();
    assert!(archived.indexes.contains_key("archived_manual"));
    let ordinary = completed
        .relation("app_partition_ddl", "ordinary_child")
        .unwrap();
    let merged = ordinary
        .columns
        .iter()
        .find(|column| column.name == "merged")
        .unwrap();
    assert!(merged.local);
    assert_eq!(merged.inheritance_count, 1);
    assert_eq!(merged.default_expression.as_deref(), Some("9"));
    assert!(ordinary
        .columns
        .iter()
        .any(|column| column.name == "inherited_amount"));
    assert!(ordinary.check_constraints.contains_key("ordinary_check"));
    assert!(!ordinary.check_constraints.contains_key("local_check"));

    let refs: Vec<_> = files
        .iter()
        .map(|(name, facts)| (name.as_str(), facts))
        .collect();
    let incomplete = SchemaState::from_named_files(&refs);
    let events = incomplete.relation("app_partition_ddl", "events").unwrap();
    assert!(events.indexes.contains_key("late_pending"));
    assert!(events.coverage.columns.is_proven());
    assert!(!events.coverage.indexes.is_proven());
    assert!(incomplete
        .relation("app_partition_ddl", "archived")
        .unwrap()
        .coverage
        .indexes
        .is_proven());
}

#[test]
fn renames_relations_and_constraints_without_losing_dependency_links() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-alter-mutations"),
        &["5_rename_dependencies.sql"],
    );
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    assert!(
        state.opaque_statements.is_empty(),
        "{:#?}",
        state.opaque_statements
    );
    let parent = state.relation("public", "partition_parent").unwrap();
    let child = state.relation("public", "partition_child").unwrap();
    assert_eq!(
        child.partition_of,
        Some(("public".into(), "partition_parent".into()))
    );
    assert_eq!(
        child.indexes["partition_child_pkey"].partition_of,
        Some((
            "public".into(),
            "partition_parent".into(),
            "partition_root_pkey".into()
        ))
    );
    assert_eq!(
        parent.foreign_keys["endpoint_link"].referenced_table,
        "endpoint"
    );
    let inherited_fk = &child.foreign_keys["anchor_link"];
    assert_eq!(
        inherited_fk.partition_of,
        Some((
            "public".into(),
            "partition_parent".into(),
            "endpoint_link".into()
        ))
    );
    assert_eq!(inherited_fk.referenced_table, "endpoint");
    assert!(child.check_constraints.contains_key("positive_id"));
    assert!(!child.check_constraints.contains_key("valid_id"));
    let sequence = &state.sequences[&("public".into(), "anchor_id_seq".into())];
    assert_eq!(
        sequence.owned_by,
        Some(("public".into(), "endpoint".into(), "id".into()))
    );
    let inheritance = state.relation("public", "inheritance_child").unwrap();
    assert_eq!(
        inheritance.inherited_from,
        [("public".into(), "inheritance_parent".into())]
    );
    assert_eq!(
        inheritance.check_constraints["positive_inherited_id"].inheritance_count,
        1
    );
}

#[test]
fn conditional_alter_leaves_only_affected_schema_categories_unproven() {
    use no_mistakes_postgres_sql::SchemaCoverageCategory as Cat;

    let loaded = load_sql_files(
        &fixture_dir("ddl-alter-mutations"),
        &["6_conditional_alter.sql"],
    );
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    let cases: &[(&str, &[Cat])] = &[
        ("type_target", &[Cat::Columns, Cat::Indexes]),
        (
            "column_target",
            &[
                Cat::Partitions,
                Cat::Columns,
                Cat::Constraints,
                Cat::Indexes,
                Cat::Triggers,
                Cat::Rls,
            ],
        ),
        ("constraint_target", &[Cat::Constraints, Cat::Indexes]),
        ("rename_target", &Cat::ALL),
        (
            "primary_target",
            &[Cat::Columns, Cat::Constraints, Cat::Indexes],
        ),
        ("unique_target", &[Cat::Constraints, Cat::Indexes]),
        ("partition_target", &[]),
        (
            "partition_candidate",
            &[
                Cat::Partitions,
                Cat::Columns,
                Cat::Constraints,
                Cat::Indexes,
                Cat::Triggers,
            ],
        ),
        (
            "inheritance_target",
            &[Cat::Partitions, Cat::Columns, Cat::Constraints],
        ),
        ("untouched", &[]),
    ];
    for (name, expected) in cases {
        let relation = state.relation("public", name).unwrap();
        for category in Cat::ALL {
            assert_eq!(
                relation.coverage.category(category).is_proven(),
                !expected.contains(&category),
                "{name}.{category:?}"
            );
        }
    }
    let child = state.relation("public", "partition_candidate").unwrap();
    assert_eq!(
        child.partition_of.as_ref(),
        Some(&("public".into(), "partition_target".into()))
    );
    assert!(child.coverage.partitions.allows_only_removal());
}

#[test]
fn cascades_foreign_keys_when_their_backing_keys_are_removed_indirectly() {
    let loaded = load_sql_files(&fixture_dir("ddl-alter-mutations"), &["7_cascade_keys.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    for name in ["partitioned_ref", "leaf_ref", "included_ref"] {
        let relation = state.relation("public", name).unwrap();
        assert!(relation.coverage.constraints.is_proven(), "{name}");
        assert!(relation.foreign_keys.is_empty(), "{name}");
    }
    for name in ["partitioned_key", "key_leaf", "included_key"] {
        let owner = state.relation("public", name).unwrap();
        assert!(owner.primary_key.is_none(), "{name}");
        assert!(owner.indexes.is_empty(), "{name}");
    }

    let ambiguous = state.relation("public", "ambiguous_ref").unwrap();
    assert!(!ambiguous.coverage.constraints.is_proven());
    let untouched = state.relation("public", "untouched_ref").unwrap();
    assert!(untouched.coverage.constraints.is_proven());
    assert!(untouched.foreign_keys.contains_key("untouched_ref_id_fkey"));
}

fn state_from_sql(sql: &str) -> SchemaState {
    let mut facts = super::extract_migration_facts(sql);
    facts.set_path(std::path::PathBuf::from("01.sql"));
    SchemaState::from_named_files(&[("01.sql", &facts)])
}

#[test]
fn rename_and_drop_column_update_qualified_included_indexes() {
    let renamed = state_from_sql(
        r#"
        CREATE TABLE public.items (id integer, code text, payload text);
        CREATE INDEX items_code_idx ON public.items (items.code) INCLUDE (code) WHERE items.code IS NOT NULL;
        ALTER TABLE public.items RENAME COLUMN code TO code_new;
        "#,
    );
    let relation = renamed.relation("public", "items").unwrap();
    let index = &relation.indexes["items_code_idx"];
    assert_eq!(index.include_columns, ["code_new"]);
    assert!(
        index
            .predicate
            .as_deref()
            .is_some_and(|pred| pred.contains("code_new")),
        "{:?}",
        index.predicate
    );
    assert!(!index.definition.contains("items.code_new"));

    let dropped = state_from_sql(
        r#"
        CREATE TABLE public.items (id integer, code text);
        CREATE INDEX items_code_idx ON public.items (items.code) WHERE items.code IS NOT NULL;
        ALTER TABLE public.items DROP COLUMN code;
        "#,
    );
    let dropped_rel = dropped.relation("public", "items").unwrap();
    assert!(!dropped_rel.indexes.contains_key("items_code_idx"));
}

#[test]
fn dropping_partitioned_parent_marks_uncertain_child_and_cascades_index_fks() {
    let uncertain_drop = state_from_sql(
        r#"
        CREATE TABLE public.parent (id integer) PARTITION BY LIST (id);
        CREATE TABLE public.child PARTITION OF public.parent FOR VALUES IN (1);
        DO $cond$
        BEGIN
            IF random() < 0.5 THEN
                EXECUTE 'ALTER TABLE public.parent DETACH PARTITION public.child';
            END IF;
        END
        $cond$;
        DROP TABLE public.parent;
        "#,
    );
    let child = uncertain_drop.relation("public", "child").unwrap();
    assert!(!child.coverage.partitions.is_proven());
    assert!(!child.coverage.columns.is_proven());

    let dropped_index = state_from_sql(
        r#"
        CREATE TABLE public.parent (id integer) PARTITION BY LIST (id);
        CREATE UNIQUE INDEX parent_id_idx ON public.parent (id);
        CREATE TABLE public.child PARTITION OF public.parent FOR VALUES IN (1);
        CREATE TABLE public.child_ref (pid integer REFERENCES public.child (id));
        DROP INDEX public.parent_id_idx CASCADE;
        "#,
    );
    let child_ref = dropped_index.relation("public", "child_ref").unwrap();
    assert!(child_ref.foreign_keys.is_empty());
}

#[test]
fn opaque_alter_index_marks_known_owner_indexes_unknown() {
    let state = state_from_sql(
        r#"
        CREATE TABLE public.items (id integer);
        CREATE INDEX items_idx ON public.items (id);
        ALTER INDEX public.items_idx SET (fillfactor = 70);
        ALTER INDEX public.missing_idx SET (fillfactor = 70);
        "#,
    );
    let items = state.relation("public", "items").unwrap();
    assert!(!items.coverage.indexes.is_proven());
    assert!(!state.opaque_statements.is_empty());
}

#[test]
fn replays_builtin_array_aliases_with_catalog_type_identity() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-array-columns/fixture/builtin-array-aliases/migrations",
    );
    let loaded = super::load_sql_files(&dir, &["01_types.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    let columns = &state.relation("public", "glyph_samples").unwrap().columns;
    let types: Vec<_> = columns.iter().map(|col| col.data_type.as_str()).collect();
    assert_eq!(
        types,
        [
            "uuid[]",
            "uuid[]",
            "uuid[]",
            "character varying(12)[]",
            "character varying(12)[]",
            "timestamp(3) with time zone[]",
            "numeric(9,0)[]",
            "numeric(9,2)[]",
            "integer[]",
        ]
    );
    assert!(columns.iter().all(|col| col.type_uncertainty.is_none()));
    assert!(columns[0].catalog_array);
    assert!(!columns[1].catalog_array);
    assert!(columns[8].catalog_array);
    let archived = &state.relation("public", "archived_glyphs").unwrap().columns;
    assert_eq!(archived[0].data_type, "_uuid");
    assert!(archived[0].type_uncertainty.is_none());
    assert_eq!(archived[1].data_type, "_int4");
    assert!(archived[1].type_uncertainty.is_some());
    let temporary = &state.relation("public", "session_glyphs").unwrap().columns;
    assert_eq!(temporary[0].data_type, "_int4");
    assert_eq!(temporary[1].data_type, "_int2");
    assert!(temporary.iter().all(|col| col.type_uncertainty.is_some()));
    let catalog = &state.relation("public", "priority_glyphs").unwrap().columns[0];
    assert_eq!(catalog.data_type, "integer[]");
    assert!(catalog.type_uncertainty.is_none());
}

#[test]
fn builtin_array_aliases_survive_an_unrelated_type_drop() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-array-columns/fixture/builtin-array-type-identity/migrations",
    );
    let loaded = super::load_sql_files(&dir, &["01_bindings.sql"]);
    let state = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    let drafts = state.relation("public", "glyph_drafts").unwrap();
    assert!(drafts.coverage.columns.is_proven());
    assert_eq!(drafts.columns.len(), 3);
    assert!(drafts.columns[0].catalog_array);
    assert!(drafts.columns[2].catalog_array);
}
