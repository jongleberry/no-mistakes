// cspell:ignore sqlmigrate
use super::super::super::{
    report, CatalogCheckInputs, CheckFactMap, Projections, SchemaState, Scope,
};
use super::Reader;
use crate::codebase::{rules::source_store_for_files, ts_resolver::normalize_path};
use crate::config::v2::load_v2_config;
use no_mistakes_postgres_engine::catalog::supplement::{
    static_projection, supplement_from_value, CatalogTreatment,
};
use no_mistakes_postgres_sql::{extract_migration_facts, schema_state::PossibleTypeSchemas};
use std::path::PathBuf;

fn root() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/django-replay"),
    )
}

fn replay(paths: &[String], config: &str) -> Result<SchemaState, String> {
    replay_with_facts(paths, config).map(|(state, _)| state)
}

fn replay_with_facts(
    paths: &[String],
    config: &str,
) -> Result<(SchemaState, std::sync::Arc<Vec<super::SqlSchemaFileFacts>>), String> {
    let root = root();
    let mut files = paths.iter().map(|p| root.join(p)).collect::<Vec<_>>();
    files.push(root.join("forms_settings.py"));
    let mut config = load_v2_config(&root, Some(&root.join(config))).unwrap();
    let apps = &mut config
        .projects
        .get_mut("store")
        .unwrap()
        .postgres
        .as_mut()
        .unwrap()
        .django_migrations;
    let (audit, shop): (Vec<_>, Vec<_>) = paths
        .iter()
        .cloned()
        .partition(|path| path.starts_with("audit/") || path.starts_with("accounts/"));
    apps.get_mut("shop").unwrap().include = shop;
    apps.remove("audit");
    if !audit.is_empty() {
        let mut app = apps["shop"].clone();
        app.include = audit;
        apps.insert("audit".into(), app);
    }
    let input = CatalogCheckInputs {
        root: &root,
        config: &config,
        files: &files,
        sources: &source_store_for_files(&files),
        facts: &CheckFactMap::default(),
        request: Default::default(),
    };
    let mut reader = Reader::new(&input).unwrap();
    let mut cache = Projections::default();
    let mut reports = report::new_reports(&[]).unwrap();
    let mut scope = Scope::default();
    if !reader
        .prepare(
            &input,
            &config.rules[0],
            &mut scope,
            &mut cache,
            &mut reports,
        )
        .unwrap()
    {
        return Err(reports.warnings.into_iter().next().unwrap());
    }
    Ok((
        cache.states.remove(&scope.migrations).unwrap(),
        reader.generated.remove(&config.rules[0].projects).unwrap(),
    ))
}

#[test]
fn django_sqlmigrate_matches_each_branch_and_merge() {
    let mut paths = Vec::new();
    let mut expected = Vec::new();
    for name in ["0001_initial", "0002_fields", "0002_table", "0003_merge"] {
        paths.insert(0, format!("shop/migrations/{name}.py"));
        let sql = std::fs::read_to_string(root().join(format!("sqlmigrate/{name}.sql"))).unwrap();
        expected.push(extract_migration_facts(&sql));
        let reference = SchemaState::from_migration_files(&expected.iter().collect::<Vec<_>>());
        let actual = replay(&paths, ".no-mistakes.yml").unwrap();
        assert!(
            actual.opaque_statements.is_empty(),
            "{:?}",
            actual.opaque_statements
        );
        let tables = |state: &SchemaState| {
            static_projection(state, Some("public"))
                .unwrap()
                .tables()
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(tables(&actual), tables(&reference), "{name}");
        assert_eq!(actual.relations.len(), if paths.len() < 3 { 4 } else { 3 });
    }
    paths.insert(0, "audit/migrations/0001_history.py".into());
    expected.push(extract_migration_facts(
        &std::fs::read_to_string(root().join("audit/history.sql")).unwrap(),
    ));
    let reference = SchemaState::from_migration_files(&expected.iter().collect::<Vec<_>>());
    let actual = replay(&paths, ".no-mistakes.yml").unwrap();
    assert_eq!(
        actual.migration_order.last().unwrap(),
        "audit/migrations/0001_history.py"
    );
    let sql = static_projection(&reference, Some("public")).unwrap();
    let django = static_projection(&actual, Some("public")).unwrap();
    assert_eq!(
        django.table("history").unwrap(),
        sql.table("history").unwrap()
    );
    let sql = std::fs::read_to_string(root().join("implicit/0001_keys.sql")).unwrap();
    let reference = SchemaState::from_migration_files(&[&extract_migration_facts(&sql)]);
    let actual = replay(&["implicit/0001_keys.py".into()], "keys.yml").unwrap();
    let expected = static_projection(&reference, Some("public")).unwrap();
    let projected = static_projection(&actual, Some("public")).unwrap();
    for table in expected.tables() {
        assert_eq!(Some(table), projected.table(&table.name));
    }
}

#[test]
fn django_unknown_keys_are_local_and_resolve_from_the_catalog() {
    let state = replay(&["implicit/0001_keys.py".into()], "implicit.yml").unwrap();
    let catalog = static_projection(&state, Some("public")).unwrap();
    for (table, name) in [
        ("shop_owner", "id"),
        ("shop_item", "owner_id"),
        ("shop_item", "id"),
    ] {
        let col = catalog
            .table(table)
            .unwrap()
            .columns
            .iter()
            .find(|c| c.name == name)
            .unwrap();
        assert!(matches!(
            col.type_uncertainty.as_ref().unwrap().possible_schemas,
            PossibleTypeSchemas::UnknownKey
        ));
    }
    assert!(catalog.table("shop_owner").unwrap().columns[1]
        .type_uncertainty
        .is_none());
    let supplied =
        serde_json::from_str(&std::fs::read_to_string(root().join("keys.json")).unwrap()).unwrap();
    let result = supplement_from_value(&state, Some("public"), supplied).unwrap();
    assert!(
        result.conflicts.iter().all(|c| c.field != "dataType"),
        "{:?}",
        result.conflicts
    );
    let filled = result.project(CatalogTreatment::Sql).unwrap();
    for (table, ordinal, ty) in [
        ("shop_owner", 0, "bigint"),
        ("shop_item", 1, "bigint"),
        ("shop_item", 0, "integer"),
    ] {
        let col = &filled.table(table).unwrap().columns[ordinal];
        assert_eq!(col.data_type, ty);
        assert!(col.type_uncertainty.is_none());
    }
}

#[test]
fn django_opaque_operations_do_not_supply_negative_evidence() {
    for name in [
        "custom",
        "swappable",
        "separate",
        "python",
        "computed",
        "cycle",
        "unparsed",
        "dynamic",
        "state",
        "unsupported",
        "opaque_sql",
    ] {
        let path = format!("cases/{name}.py");
        let warning = replay(std::slice::from_ref(&path), "implicit.yml").unwrap_err();
        assert!(
            warning.contains("incomplete Django schema evidence") && warning.contains(&path),
            "{warning}"
        );
    }
}

#[test]
fn django_unknown_keys_are_never_inferred_from_a_sql_type_name() {
    let sql = std::fs::read_to_string(root().join("type-name.sql")).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[("type-name.sql", &facts)]);
    let catalog = static_projection(&state, Some("public")).unwrap();
    let key = &catalog.table("local_keys").unwrap().columns[0];
    assert_eq!(key.data_type, "nm_django_implicit_key");
    assert!(!matches!(
        key.type_uncertainty.as_ref().map(|u| &u.possible_schemas),
        Some(PossibleTypeSchemas::UnknownKey)
    ));
}

#[test]
fn django_sqlmigrate_keeps_deferred_targets_and_created_index_names() {
    let mut paths = Vec::new();
    let mut sql = Vec::new();
    for name in ["0001_create", "0002_rename", "0003_alter"] {
        paths.push(format!("rename/{name}.py"));
        let ddl = std::fs::read_to_string(root().join(format!("rename/{name}.sql"))).unwrap();
        sql.push(extract_migration_facts(&ddl));
        let expected = SchemaState::from_migration_files(&sql.iter().collect::<Vec<_>>());
        let actual = replay(&paths, ".no-mistakes.yml").unwrap();
        let expected = static_projection(&expected, Some("public")).unwrap();
        let actual = static_projection(&actual, Some("public")).unwrap();
        let child = actual.table("shop_renamed").unwrap();
        assert_eq!(child, expected.table("shop_renamed").unwrap(), "{name}");
        assert_eq!(child.foreign_keys.len(), 1);
        assert_eq!(
            child
                .indexes
                .iter()
                .any(|idx| idx.name == "shop_renamed_code_3f9c4bfc"),
            name != "0003_alter"
        );
    }
}

#[test]
fn django_review_pinned_columns_match_postgres() {
    let state = replay(&["review/0001_pinned.py".into()], ".no-mistakes.yml").unwrap();
    let catalog = static_projection(&state, Some("public")).unwrap();
    let table = catalog.table("shop_category").unwrap();
    assert_eq!(
        table
            .columns
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>(),
        ["id", "code", "parent_id"]
    );
}

#[test]
fn django_review_module_mutation_skips_history() {
    let warning = replay(&["review/0001_mutation.py".into()], ".no-mistakes.yml").unwrap_err();
    assert!(
        warning.contains("incomplete Django schema evidence")
            && warning.contains("references Migration"),
        "{warning}"
    );
}

#[test]
fn django_review_deferred_objects_keep_operation_lines() {
    use no_mistakes_postgres_sql::schema_state::SqlSchemaEventKind;
    let (state, files) =
        replay_with_facts(&["review/0001_lines.py".into()], ".no-mistakes.yml").unwrap();
    let facts = files[0].ddl_facts();
    let catalog = static_projection(&state, Some("public")).unwrap();
    assert_eq!(
        catalog.table("shop_node_links").unwrap().foreign_keys.len(),
        2
    );
    let mut keys = facts
        .foreign_keys
        .iter()
        .map(|key| key.line)
        .collect::<Vec<_>>();
    keys.sort_unstable();
    assert_eq!(keys, [8, 8, 8, 22]);
    let mut indexes = facts.indexes.iter().map(|idx| idx.line).collect::<Vec<_>>();
    indexes.sort_unstable();
    assert_eq!(indexes, [8, 8, 8, 8, 8, 8, 8, 8, 8, 23]);
    assert!(facts
        .indexes
        .iter()
        .any(|idx| idx.name.as_ref().is_some_and(|n| n.ends_with("_like"))));
    let mut constraints = Vec::new();
    let mut tables = Vec::new();
    for event in &facts.schema_events {
        match &event.kind {
            SqlSchemaEventKind::AddConstraint { .. } => constraints.push(event.line),
            SqlSchemaEventKind::CreateTable(_) => tables.push(event.line),
            _ => (),
        }
    }
    constraints.sort_unstable();
    assert_eq!(constraints, [8, 8, 8, 8, 8, 22, 24]);
    assert_eq!(tables, [7, 7, 8, 8]);
    assert!(facts.schema_events.iter().any(|event| event.line == 25));
}

#[test]
fn django_review_postgres_field_types() {
    let state = replay(&["review/0001_types.py".into()], ".no-mistakes.yml").unwrap();
    let catalog = static_projection(&state, Some("public")).unwrap();
    let table = catalog.table("shop_item").unwrap();
    assert!(table.indexes.iter().all(|idx| !idx.name.contains("slug")));
    let types = table
        .columns
        .iter()
        .map(|c| c.data_type.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        types,
        [
            "integer",
            "numeric(8,2)",
            "character varying(254)",
            "character varying(50)",
            "character varying(200)",
            "integer",
            "bigint",
            "smallint",
            "time without time zone",
            "interval",
            "bytea",
            "inet",
            "inet",
            "boolean",
            "character varying(100)",
            "character varying(120)",
            "character varying(100)"
        ]
    );
}

#[test]
fn django_review_self_reference_uses_implicit_or_later_key() {
    let state = replay(&["review/0001_implicit.py".into()], ".no-mistakes.yml").unwrap();
    let catalog = static_projection(&state, Some("public")).unwrap();
    for (name, ty) in [("shop_tree", "bigint"), ("shop_late", "smallint")] {
        let table = catalog.table(name).unwrap();
        assert_eq!(table.foreign_keys.len(), 1);
        let parent = table
            .columns
            .iter()
            .find(|col| col.name == "parent_id")
            .unwrap();
        assert_eq!(parent.data_type, ty);
    }
}

#[test]
fn django_review_computed_precision_is_incomplete() {
    let warning = replay(&["review/0001_computed.py".into()], ".no-mistakes.yml").unwrap_err();
    assert!(warning.contains("computed max_digits"), "{warning}");
}

#[test]
fn django_forms_match_postgres_after_each_migration() {
    let mut paths = Vec::new();
    let mut expected = Vec::new();
    for (app, name) in [
        ("accounts", "0001_member"),
        ("forms", "0001_entry"),
        ("forms", "0002_drop"),
    ] {
        paths.push(format!("{app}/{name}.py"));
        let sql = std::fs::read_to_string(root().join(format!("sqlmigrate/{name}.sql"))).unwrap();
        expected.push(extract_migration_facts(&sql));
        if paths.len() == 1 {
            continue;
        }
        let reference = SchemaState::from_migration_files(&expected.iter().collect::<Vec<_>>());
        let reference = static_projection(&reference, Some("public")).unwrap();
        for config in ["forms.yml", "literal.yml"] {
            let state = replay(&paths, config).unwrap();
            let actual = static_projection(&state, Some("public")).unwrap();
            for table in reference.tables() {
                assert_eq!(actual.table(&table.name), Some(table), "{name} {config}");
            }
        }
    }
}

#[test]
fn django_forms_require_known_user_and_forward_noop() {
    for (path, config, reason) in [
        ("forms/0001_entry.py", "implicit.yml", "AUTH_USER_MODEL"),
        ("forms/0001_entry.py", "literal.yml", "initial migration"),
        (
            "review/0001_shadow.py",
            "implicit.yml",
            "custom or computed field",
        ),
        (
            "review/0001_custom.py",
            "implicit.yml",
            "missing django.db models import",
        ),
        (
            "review/0001_page.py",
            "literal.yml",
            "unsupported swappable setting",
        ),
        (
            "review/0001_reverse.py",
            "implicit.yml",
            "opaque database operation",
        ),
    ] {
        let warning = replay(&[path.into()], config).unwrap_err();
        assert!(warning.contains(reason), "{warning}");
    }
}
