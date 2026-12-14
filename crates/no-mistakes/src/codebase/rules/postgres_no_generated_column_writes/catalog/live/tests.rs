use super::{live_tables, tables_before, LiveTables};
use crate::codebase::postgres::{extract_migration_facts, SchemaCatalog};
use std::path::{Path, PathBuf};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/cascade-columns",
    )
}

#[test]
fn cascade_discards_only_dependent_catalog_placeholders_before_guarded_adds() {
    let root = fixture();
    let sources = crate::codebase::rules::source_store_for_files(&[root.join("schema.json")]);
    let catalog = SchemaCatalog::load(&root, "schema.json", &sources).unwrap();
    let mut facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/cascade-columns/catalog-migration.sql"
    )));
    facts.path = root.join("catalog-migration.sql");
    let baseline = super::super::snapshot::before_migrations(&catalog, &[&facts]).unwrap();
    let dropped = tables_before(&[&facts], &facts.path, 2, 1, &baseline);
    assert!(dropped["items"]
        .columns
        .iter()
        .all(|column| column.name != "g"));
    let replayed = live_tables(&[&facts], &baseline);
    let table = &replayed["items"];
    let columns: Vec<_> = table
        .columns
        .iter()
        .map(|column| (column.name, column.generated))
        .collect();
    assert_eq!(
        columns,
        [("id", false), ("A", false), ("other", true), ("g", false)]
    );
    assert!(!table.has_known_order());
}

#[test]
fn cascade_keeps_dependencies_of_columns_added_by_migrations() {
    let facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/cascade-columns/ddl-migration.sql"
    )));
    let replayed = live_tables(&[&facts], &LiveTables::default());
    let columns: Vec<_> = replayed["items"]
        .columns
        .iter()
        .map(|column| (column.name, column.generated))
        .collect();
    assert_eq!(columns, [("A", false), ("other", true), ("g", false)]);
}

#[test]
fn replay_preserves_generated_guards_across_repeated_and_ambiguous_ddl() {
    let root = fixture();
    let schema = "guarded-replay-schema.json";
    let sources = crate::codebase::rules::source_store_for_files(&[root.join(schema)]);
    let catalog = SchemaCatalog::load(&root, schema, &sources).unwrap();
    let facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/cascade-columns/guarded-replay.sql"
    )));
    let baseline = super::super::snapshot::before_migrations(&catalog, &[&facts]).unwrap();
    assert_eq!(baseline.len(), 1);
    let replayed = live_tables(&[&facts], &baseline);
    assert!(replayed["app.items"].columns[1].generated);
    assert!(replayed["app.items"].has_known_order());
    assert!(replayed.contains_key("pg_temp.session_items"));
    assert!(!replayed.contains_key("absent_items"));
    for name in ["first_schema.shared_items", "second_schema.shared_items"] {
        assert_eq!(replayed[name].columns[0].name, "id");
    }
}

#[test]
fn baseline_reconstructs_only_the_schema_selected_for_an_unqualified_alter() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/active-ddl-baseline",
    );
    let sources = crate::codebase::rules::source_store_for_files(&[root.join("schema.json")]);
    let catalog = SchemaCatalog::load(&root, "schema.json", &sources).unwrap();
    let facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/active-ddl-baseline/migration.sql"
    )));
    let baseline = super::super::snapshot::before_migrations(&catalog, &[&facts]).unwrap();
    assert_eq!(baseline["public.invoices"].columns.len(), 1);
    assert!(baseline["audit.invoices"].columns[1].generated);
    let replayed = live_tables(&[&facts], &baseline);
    assert!(replayed["public.invoices"].columns[1].generated);
}

#[test]
fn guarded_cascade_drop_of_absent_column_preserves_complete_and_ordered_flags() {
    let sql = "\
CREATE TABLE items (id int, g int GENERATED ALWAYS AS (id + 1) STORED);
ALTER TABLE items DROP COLUMN IF EXISTS absent CASCADE;";
    let facts = extract_migration_facts(sql);
    let replayed = live_tables(&[&facts], &LiveTables::default());
    assert!(replayed["items"].has_known_order());
}

#[test]
fn qualified_alter_preserves_ambient_bare_visibility_even_with_peer_schema() {
    let sql = "\
CREATE TABLE items (id int, g int GENERATED ALWAYS AS (id + 1) STORED);
CREATE TABLE audit.items (id int);
ALTER TABLE public.items ADD COLUMN note text;";
    let facts = extract_migration_facts(sql);
    let replayed = live_tables(&[&facts], &LiveTables::default());
    assert!(replayed["public.items"].identity.visible_by_bare);
    let catalog = super::super::catalog_from_tables(&replayed, &[]);
    assert!(catalog.get("items").is_some_and(|table| table.generated.contains("g")));
}

#[test]
fn skipped_if_exists_qualified_alter_does_not_rekey_or_poison_ambient_bare_table() {
    let sql = "\
CREATE TABLE items (id int, g int);
CREATE TABLE archive.items (id int, g int);
ALTER TABLE IF EXISTS audit.items ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;";
    let facts = extract_migration_facts(sql);
    let replayed = live_tables(&[&facts], &LiveTables::default());
    assert!(!replayed.contains_key("audit.items"));
    let catalog = super::super::catalog_from_tables(&replayed, &[]);
    assert!(catalog.get("items").is_none());
}

#[test]
fn non_public_qualified_alter_preserves_ambient_bare_visibility_with_peer_namesake() {
    let sql = "\
SET search_path TO audit;
CREATE TABLE items (id int);
CREATE TABLE archive.items (id int, g int);
ALTER TABLE audit.items ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;";
    let facts = extract_migration_facts(sql);
    let replayed = live_tables(&[&facts], &LiveTables::default());
    assert!(replayed["audit.items"].identity.visible_by_bare);
    let catalog = super::super::catalog_from_tables(&replayed, &[]);
    let resolved = catalog.get("items").expect("bare items resolves to audit.items");
    assert_eq!(resolved.name, "audit.items");
    assert!(resolved.generated.contains("g"));
    assert!(catalog.get("archive.items").is_none());

    let ambient_sql = "\
CREATE TABLE items (id int);
CREATE TABLE public.items (id int, g int);
ALTER TABLE audit.items ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;";
    let ambient_facts = extract_migration_facts(ambient_sql);
    let ambient_replayed = live_tables(&[&ambient_facts], &LiveTables::default());
    assert!(!ambient_replayed["audit.items"].identity.visible_by_bare);
    let ambient_catalog = super::super::catalog_from_tables(&ambient_replayed, &[]);
    assert!(ambient_catalog.get("items").is_none());
}

#[test]
fn ordered_unresolved_add_tracks_and_retires_candidate_schemas() {
    let partial_sql = "\
CREATE TABLE audit.items (id int);
CREATE TABLE keep.items (id int);
SET search_path TO app, public;
ALTER TABLE items ADD COLUMN IF NOT EXISTS g int GENERATED ALWAYS AS (id + 1) STORED;
SELECT set_config('search_path', current_user, false);
ALTER TABLE items ADD COLUMN x int;
ALTER TABLE app.items DROP COLUMN g;";
    let partial = extract_migration_facts(partial_sql);
    let replayed = live_tables(&[&partial], &LiveTables::default());
    assert!(!replayed["keep.items"].ordered);
    assert_eq!(replayed.unresolved_adds.len(), 2);
    assert!(replayed.unresolved_adds[0].retired_schemas.contains("app"));

    let retired_sql = format!("{partial_sql}\nALTER TABLE public.items DROP COLUMN g;");
    let retired = extract_migration_facts(&retired_sql);
    let retired_replayed = live_tables(&[&retired], &LiveTables::default());
    assert_eq!(retired_replayed.unresolved_adds.len(), 1);
    assert_eq!(retired_replayed.unresolved_adds[0].column, "x");
}

#[test]
fn live_view_rename_set_schema_and_drop_paths() {
    let sql = "\
CREATE VIEW public.v AS SELECT 1;
ALTER VIEW public.v RENAME TO w;
CREATE VIEW bare_v AS SELECT 1;
ALTER VIEW bare_v RENAME TO bare_w;
SET search_path TO app, public;
CREATE VIEW ov AS SELECT 1;
DROP VIEW archive.ov;
DROP VIEW public.ov;
ALTER VIEW app.ov RENAME TO ow;
CREATE VIEW public.mv AS SELECT 1;
ALTER VIEW public.mv SET SCHEMA archive;
CREATE VIEW om AS SELECT 1;
ALTER VIEW om SET SCHEMA archive;
CREATE VIEW opt_m AS SELECT 1;
ALTER VIEW IF EXISTS opt_m SET SCHEMA archive;
CREATE VIEW rem AS SELECT 1;
SET search_path TO archive;
DROP VIEW rem;
SET search_path TO app;
DROP VIEW rem;
RESET search_path;
DROP VIEW rem;
SET search_path TO app, public;
CREATE VIEW qrem AS SELECT 1;
DROP VIEW app.qrem;
DROP VIEW public.qrem;
CREATE TEMP TABLE seed (id int);
SELECT set_config('search_path', current_user, false);
CREATE VIEW amb AS SELECT id FROM seed;
CREATE VIEW amb AS SELECT id FROM seed;
RESET search_path;
DROP VIEW amb;
CREATE VIEW uniq_q AS SELECT 1;";
    let mut base = LiveTables::default();
    base.occupied_views.insert("public.only_q".into());
    let seq = format!("{sql}\nDROP VIEW only_q;");
    let facts = extract_migration_facts(&seq);
    let replayed = live_tables(&[&facts], &base);
    assert!(replayed.occupied_views.contains("public.w"));
    assert!(replayed.occupied_views.contains("bare_w"));
    assert!(replayed.occupied_views.contains("app.ow"));
    assert!(replayed.occupied_views.contains("archive.mv"));
    assert!(replayed.occupied_views.contains("archive.om"));
    assert!(replayed.occupied_views.contains("opt_m"));
    assert!(!replayed.occupied_views.contains("rem"));
    assert!(!replayed.occupied_views.contains("qrem"));
    assert!(!replayed.occupied_views.contains("amb"));
    assert!(!replayed.occupied_views.contains("public.only_q"));
}

#[test]
fn temp_dep_view_classification_and_schema_existence() {
    let mut direct = LiveTables::default();
    super::views::temp_deps::record_possibly_temp(
        &mut direct,
        "single_uncertain",
        Some(&no_mistakes_postgres_sql::types::SqlCreationNamespace::Single("app".into())),
    );
    super::views::temp_deps::record_possibly_temp(
        &mut direct,
        "temp_only_uncertain",
        Some(&no_mistakes_postgres_sql::types::SqlCreationNamespace::Ordered(vec!["pg_temp".into()])),
    );
    assert!(direct.occupied_views.contains("single_uncertain"));
    assert!(direct.occupied_views.contains("temp_only_uncertain"));

    let sql = "\
CREATE TABLE app.other (id int);
CREATE TEMP TABLE seed (id int);
CREATE TABLE public.perm_only (id int);
CREATE VIEW pg_temp.explicit_t AS SELECT 1;
CREATE VIEW perm_dep_v AS SELECT id FROM public.other JOIN perm_only ON true;
SET search_path TO app, pg_temp;
CREATE VIEW app_exists_v AS SELECT 1;
SELECT set_config('search_path', current_user, false);
CREATE VIEW unres_temp AS SELECT id FROM seed;
CREATE VIEW app.dup_v AS SELECT 1;
CREATE VIEW public.dup_v AS SELECT 1;
SET search_path TO app, public;
CREATE VIEW dup_v AS SELECT 1;";
    let facts = extract_migration_facts(sql);
    let replayed = live_tables(&[&facts], &LiveTables::default());
    assert!(replayed.occupied_views.contains("pg_temp.explicit_t"));
    assert!(replayed.occupied_views.contains("app.app_exists_v"));
    assert!(replayed.occupied_views.contains("unres_temp"));
    assert!(!replayed.ordered_view_schemas.contains_key("dup_v"));
}

#[test]
fn baseline_view_rewind_downgrade_rename_and_set_schema() {
    let downgrade_cat = SchemaCatalog::from_json(
        r#"{"formatVersion":2,"coverage":"complete","tables":{},"views":{"v":{"materialized":false,"definition":"SELECT 1"},"public.vq":{"materialized":false,"definition":"SELECT 1"}}}"#,
    )
    .unwrap();
    let dg_facts = extract_migration_facts(
        "CREATE TEMP TABLE seed (id int);\nSET search_path TO public, pg_temp;\nCREATE VIEW v AS SELECT id FROM seed;\nCREATE VIEW vq AS SELECT id FROM seed;\nCREATE VIEW absent_v AS SELECT id FROM seed;",
    );
    let dg_base = super::super::snapshot::before_migrations(&downgrade_cat, &[&dg_facts]).unwrap();
    assert!(dg_base.occupied_views.contains("v"));
    assert!(dg_base.occupied_views.contains("vq"));

    let multi_cat = SchemaCatalog::from_json(
        r#"{"formatVersion":2,"coverage":"complete","tables":{},"views":{"public.v":{"materialized":false,"definition":"SELECT 1"},"public.w":{"materialized":false,"definition":"SELECT 1"},"audit.w":{"materialized":false,"definition":"SELECT 1"},"app.aw":{"materialized":false,"definition":"SELECT 1"},"archive.sv":{"materialized":false,"definition":"SELECT 1"},"archive.gv":{"materialized":false,"definition":"SELECT 1"},"archive.mt_set":{"materialized":false,"definition":"SELECT 1"}}}"#,
    )
    .unwrap();
    let multi_facts = extract_migration_facts(
        "CREATE VIEW v AS SELECT 1;\nSET search_path TO app, public;\nDROP VIEW dropped;\nRESET search_path;\nALTER VIEW rw1 RENAME TO w;\nALTER VIEW IF EXISTS rw2 RENAME TO aw;\nSET search_path TO app, public;\nALTER VIEW IF EXISTS ow_opt RENAME TO aw;\nALTER VIEW ow_missing RENAME TO missing_dest;\nCREATE TEMP VIEW mt_ren AS SELECT 1;\nCREATE TEMP VIEW mt_set AS SELECT 1;\nSET search_path TO app, pg_temp;\nALTER VIEW mt_ren RENAME TO aw;\nALTER VIEW mt_set SET SCHEMA archive;\nRESET search_path;\nALTER VIEW pg_temp.ig SET SCHEMA archive;\nCREATE TABLE IF NOT EXISTS public.sv_src (id int);\nALTER VIEW public.sv_src SET SCHEMA archive;\nSET search_path TO app, public;\nDROP TABLE IF EXISTS gv;\nSET search_path TO app;\nALTER VIEW IF EXISTS gv SET SCHEMA archive;",
    );
    let multi_base = super::super::snapshot::before_migrations(&multi_cat, &[&multi_facts]).unwrap();
    assert!(multi_base.occupied_views.contains("rw1"));
    assert!(multi_base.occupied_views.contains("app.mt_ren"));
    assert!(multi_base.occupied_views.contains("app.mt_set"));
    assert!(multi_base.occupied_views.contains("gv"));

    let single_cat = SchemaCatalog::from_json(
        r#"{"formatVersion":2,"coverage":"complete","tables":{},"views":{"public.sw":{"materialized":false,"definition":"SELECT 1"},"bw":{"materialized":false,"definition":"SELECT 1"},"archive.av":{"materialized":false,"definition":"SELECT 1"}}}"#,
    )
    .unwrap();
    let single_facts = extract_migration_facts(
        "ALTER VIEW sv1 RENAME TO sw;\nALTER VIEW br RENAME TO bw;\nALTER VIEW public.av SET SCHEMA archive;\nALTER VIEW missing_r RENAME TO missing_d;\nSET search_path TO pg_temp;\nALTER VIEW pgt SET SCHEMA archive;\nRESET search_path;\nALTER VIEW IF EXISTS public.sv_miss SET SCHEMA archive;\nALTER VIEW IF EXISTS missing_r RENAME TO missing_d;",
    );
    let single_base =
        super::super::snapshot::before_migrations(&single_cat, &[&single_facts]).unwrap();
    assert!(single_base.occupied_views.contains("public.sv1"));
    assert!(single_base.occupied_views.contains("br"));
    assert!(single_base.occupied_views.contains("public.av"));
    assert!(single_base.occupied_views.contains("missing_r"));
}

#[test]
fn generated_column_replay_respects_guards_temp_order_and_cascade() {
    let file = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-generated-replay/schema.sql"
    )));
    let live = live_tables(&[&file], &LiveTables::default());
    let columns = |key: &str| {
        live[key]
            .columns
            .iter()
            .map(|column| (column.name, column.generated))
            .collect::<Vec<_>>()
    };
    assert_eq!(columns("items"), [("id", false), ("g", true)]);
    assert!(!live.contains_key("audit.items"));
    assert!(live["public.items"].creation_uncertain);
    assert!(columns("public.items").is_empty());
    assert_eq!(columns("app.entries"), [("id", false), ("g", false)]);
    assert_eq!(columns("app.\"a.b\""), [("id", false), ("normalized", true)]);
}

#[test]
fn generated_column_replay_does_not_infer_missing_peers_from_an_earlier_path() {
    let file = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-generated-replay/peers.sql"
    )));
    let live = live_tables(&[&file], &LiveTables::default());
    assert!(live.contains_key("guarded_peer"));
    assert!(live["public.guarded_peer"].creation_uncertain);
    assert!(live["app.reset_peer"].columns[1].generated);
    assert!(live["verified.first_peer"].columns[1].generated);
    for key in ["public.dropped_path", "public.renamed_path"] {
        assert!(live[key].columns.iter().any(|col| col.name == "g" && col.generated), "{key}");
    }
    assert!(live["public.maybe_dropped"].creation_uncertain);
    assert!(live["public.maybe_dropped"].columns.is_empty());
    assert!(live["app.maybe_dropped"].possibly_dropped);
    assert!(!live["app.maybe_dropped"].creation_uncertain);
    assert_eq!(live["app.maybe_dropped"].columns[0].name, "id");
    assert!(!live.contains_key("public.first_peer"));
    assert!(!live["public.role_peer"].columns[1].generated);
    assert!(live.unresolved_adds.iter().any(|add| add.bare == "role_peer" && add.generated));
    for name in ["public.mixed_peer", "app.single_peer"] {
        let column = live[name].columns.iter().find(|col| col.name == "g").unwrap();
        assert!(!column.generated, "{name}");
    }
}

#[test]
fn generated_column_bare_mutations_preserve_qualified_namesakes() {
    let file = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-generated-replay/bare.sql"
    )));
    let live = live_tables(&[&file], &LiveTables::default());
    assert!(!live["single_match"].columns[1].generated);
    assert!(live["audit.single_match"].columns[1].generated);
    assert!(!live["items"].columns[1].generated);
    assert!(live["items"].columns[2].generated);
    assert!(!live["app.items"].columns[1].generated);
    assert!(live["audit.items"].columns[1].generated);
    assert!(!live.contains_key("retired"));
    assert!(live.contains_key("app.retired") && live.contains_key("audit.retired"));
    assert_eq!(live.unresolved_adds.len(), 1);
    let pending = &live.unresolved_adds[0];
    assert_eq!((pending.bare.as_str(), pending.column.as_str()), ("ordered_peer", "g"));
    assert!(pending.generated && pending.retired_schemas.is_empty());
    assert!(live["ordered_peer"].columns[1].generated);
    let catalog = super::super::catalog_from_tables(&live, &[]);
    assert!(catalog.get("single_match").is_none());
    assert!(catalog.get("audit.single_match").unwrap().generated.contains("g"));
}

#[test]
fn generated_column_replacements_keep_qualified_survivor_definitions() {
    let file = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-generated-replay/replacements.sql"
    )));
    let live = live_tables(&[&file], &LiveTables::default());
    assert_eq!(live["guard_target"].columns.len(), 2);
    assert_eq!(live["guard_target"].columns[1].name, "definite");
    assert!(live["guard_target"].columns[1].generated);
    assert!(live.unresolved_adds.iter().any(|add| add.bare == "guard_target" && add.generated));
    assert!(!live["replaced_items"].columns[1].generated);
    for schema in ["app", "audit"] {
        assert!(live[&format!("{schema}.replaced_items")].columns[1].generated);
        let survivor = &live[&format!("{schema}.survivors")];
        assert!(survivor.possibly_dropped);
        assert!(!survivor.creation_uncertain);
        assert_eq!(survivor.columns[0].name, "id");
    }
}
