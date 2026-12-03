use super::{
    compare_catalogs, compare_indexes, generate_catalog, parse_migrations, project_catalog,
    schema_state_fixtures, Database, SchemaCatalog, SchemaState,
};
use no_mistakes_postgres_sql::SchemaTriggerMode;
use std::fmt::Write as _;

const SCHEMA: &str = "app_ddl";
const MIGRATIONS: &[&str] = &[
    "1_create.sql",
    "2_modify.sql",
    "10_remove.sql",
    "11_cascade.sql",
];

#[test]
fn differential_ddl_events_match_real_postgres_at_each_migration() {
    let Some(database) = Database::create("diff_ddl_events") else {
        return;
    };
    let dir = schema_state_fixtures().join("ddl-event-coverage");
    let migrations = parse_migrations(&dir, MIGRATIONS);
    let pairs: Vec<_> = migrations
        .iter()
        .map(|(path, facts)| (path.as_str(), facts))
        .collect();

    for (index, (path, _)) in pairs.iter().enumerate() {
        database.load(&dir.join(path));
        let state = SchemaState::from_named_files(&pairs[..=index]);
        let live = generate_catalog(&database, SCHEMA);
        let static_catalog = project_catalog(path, &state, SCHEMA);
        compare_catalogs(path, &live, &static_catalog);
        compare_functions(path, &live, &static_catalog);
        compare_views(path, &live, &static_catalog);
        compare_relation_security(path, &live, &static_catalog);

        let live_enums: Vec<_> = live.enums().collect();
        let static_enums: Vec<_> = static_catalog.enums().collect();
        assert_eq!(static_enums, live_enums, "{path}: enum labels and order");
        assert_eq!(
            trigger_facts(&state),
            database.query(
                "SELECT c.relname, t.tgname, t.tgenabled, obj_description(t.oid, 'pg_trigger')
             FROM pg_trigger t
             JOIN pg_class c ON c.oid = t.tgrelid
             JOIN pg_namespace n ON n.oid = c.relnamespace
             WHERE n.nspname = 'app_ddl' AND NOT t.tgisinternal
             ORDER BY c.relname, t.tgname"
            ),
            "{path}: trigger modes and comments"
        );
        compare_policy_facts(
            path,
            &policy_facts(&state),
            &database.query(
                "SELECT c.relname, p.polname, p.polpermissive::text,
                    pg_get_expr(p.polqual, p.polrelid), pg_get_expr(p.polwithcheck, p.polrelid),
                    obj_description(p.oid, 'pg_policy')
             FROM pg_policy p
             JOIN pg_class c ON c.oid = p.polrelid
             JOIN pg_namespace n ON n.oid = c.relnamespace
             WHERE n.nspname = 'app_ddl'
             ORDER BY c.relname, p.polname"
            ),
        );
        assert_eq!(object_comments(&state), database.query(
            "SELECT name, comment FROM (
               SELECT 'function ' || p.proname || '(' || pg_get_function_identity_arguments(p.oid) || ')' AS name,
                      obj_description(p.oid, 'pg_proc') AS comment
               FROM pg_proc p JOIN pg_namespace n ON n.oid = p.pronamespace
               WHERE n.nspname = 'app_ddl'
               UNION ALL
               SELECT 'type ' || t.typname, obj_description(t.oid, 'pg_type')
               FROM pg_type t JOIN pg_namespace n ON n.oid = t.typnamespace
               WHERE n.nspname = 'app_ddl' AND t.typtype = 'e'
             ) AS comments WHERE comment IS NOT NULL ORDER BY name"
        ), "{path}: function and enum comments");
    }
}

fn compare_functions(label: &str, live: &SchemaCatalog, static_catalog: &SchemaCatalog) {
    assert_eq!(
        static_catalog
            .functions()
            .map(|f| &f.key)
            .collect::<Vec<_>>(),
        live.functions().map(|f| &f.key).collect::<Vec<_>>(),
        "{label}: function identities"
    );
    for (live, replayed) in live.functions().zip(static_catalog.functions()) {
        assert_eq!(
            (
                &replayed.language,
                replayed.returns_trigger,
                replayed.returns_set,
                replayed.body.as_deref().map(str::trim),
            ),
            (
                &live.language,
                live.returns_trigger,
                live.returns_set,
                live.body.as_deref().map(str::trim),
            ),
            "{label}: function {}",
            live.key
        );
    }
}

fn compare_views(label: &str, live: &SchemaCatalog, static_catalog: &SchemaCatalog) {
    assert_eq!(
        static_catalog.views().map(|v| &v.name).collect::<Vec<_>>(),
        live.views().map(|v| &v.name).collect::<Vec<_>>(),
        "{label}: view names"
    );
    for (live_view, replayed) in live.views().zip(static_catalog.views()) {
        let context = format!("{label}.{}", live_view.name);
        assert_eq!(
            replayed.materialized, live_view.materialized,
            "{context}: kind"
        );
        assert_eq!(replayed.comment, live_view.comment, "{context}: comment");
        assert_eq!(
            static_catalog
                .try_view_query(&replayed.name)
                .unwrap()
                .to_string(),
            live.try_view_query(&live_view.name).unwrap().to_string(),
            "{context}: definition"
        );
        compare_indexes(
            &context,
            live_view.indexes.as_deref().unwrap(),
            replayed.indexes.as_deref().unwrap(),
        );
    }
}

fn compare_relation_security(label: &str, live: &SchemaCatalog, static_catalog: &SchemaCatalog) {
    for table in live.tables() {
        let context = format!("{label}.{}", table.name);
        let replayed = static_catalog.table(&table.name).unwrap();
        assert_eq!(
            static_catalog.has_descendants(&table.name),
            live.has_descendants(&table.name),
            "{context}: descendants"
        );
        assert_eq!(
            static_catalog.relation_row_security(&table.name),
            live.relation_row_security(&table.name),
            "{context}: row security and policies"
        );
        assert_eq!(
            replayed.triggers.len(),
            table.triggers.len(),
            "{context}: trigger count"
        );
        for (replayed, live) in replayed.triggers.iter().zip(&table.triggers) {
            assert_eq!(
                (
                    &replayed.name,
                    replayed.timing,
                    &replayed.events,
                    &replayed.update_columns,
                    replayed.for_each_row,
                    &replayed.function,
                    &replayed.arguments,
                ),
                (
                    &live.name,
                    live.timing,
                    &live.events,
                    &live.update_columns,
                    live.for_each_row,
                    &live.function,
                    &live.arguments,
                ),
                "{context}: trigger {}",
                live.name
            );
        }
    }
}

fn trigger_facts(state: &SchemaState) -> String {
    let mut facts = String::new();
    for ((schema, relation), entry) in &state.relations {
        if schema != SCHEMA {
            continue;
        }
        for (name, trigger) in &entry.triggers {
            let code = match trigger.mode {
                SchemaTriggerMode::Origin => 'O',
                SchemaTriggerMode::Disabled => 'D',
                SchemaTriggerMode::Replica => 'R',
                SchemaTriggerMode::Always => 'A',
            };
            writeln!(
                facts,
                "{relation}|{name}|{code}|{}",
                trigger.comment.as_deref().unwrap_or_default()
            )
            .unwrap();
        }
    }
    facts
}

fn policy_facts(state: &SchemaState) -> String {
    let mut facts = String::new();
    for ((schema, relation), entry) in &state.relations {
        if schema != SCHEMA {
            continue;
        }
        for (name, policy) in &entry.policies {
            writeln!(
                facts,
                "{relation}|{name}|{}|{}|{}|{}",
                policy.permissive,
                policy.using.as_deref().unwrap_or_default(),
                policy.with_check.as_deref().unwrap_or_default(),
                policy.comment.as_deref().unwrap_or_default()
            )
            .unwrap();
        }
    }
    facts
}

fn object_comments(state: &SchemaState) -> String {
    let mut comments = String::new();
    for (key, function) in &state.functions {
        if let Some(comment) = function.comment.as_ref().filter(|_| key.schema == SCHEMA) {
            writeln!(
                comments,
                "function {}({})|{comment}",
                key.name,
                key.argument_types.join(", ")
            )
            .unwrap();
        }
    }
    for ((schema, name), enum_type) in &state.enums {
        if let Some(comment) = enum_type.comment.as_ref().filter(|_| schema == SCHEMA) {
            writeln!(comments, "type {name}|{comment}").unwrap();
        }
    }
    comments
}


fn compare_policy_facts(label: &str, replayed: &str, postgres: &str) {
    let fields = |line: &str| -> [String; 6] {
        line.split('|').map(str::to_string).collect::<Vec<_>>().try_into().unwrap()
    };
    let live = postgres.lines().map(fields).collect::<Vec<_>>();
    let static_rows = replayed.lines().map(fields).collect::<Vec<_>>();
    assert_eq!(static_rows.len(), live.len(), "{label}: policy count");
    for ([table, name, permissive, using, check, comment], actual) in static_rows.iter().zip(live) {
        assert_eq!([table, name, permissive, comment], [&actual[0], &actual[1], &actual[2], &actual[5]],
            "{label}: policy metadata");
        for (expected, observed) in [(using, &actual[3]), (check, &actual[4])] {
            let matches = if expected.is_empty() || observed.is_empty() {
                expected == observed
            } else {
                super::expression_matches(expected, observed, false)
            };
            assert!(matches, "{label}.{table}.{name}: policy expression {expected} differs from {observed}");
        }
    }
}
