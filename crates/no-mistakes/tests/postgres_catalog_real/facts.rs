use super::support::{fixtures, Database};
use serde_json::{json, Value};

fn generated(label: &str) -> Option<(Database, Value)> {
    let database = Database::create(label)?;
    database.load(&fixtures().join("facts/schema.sql"));
    let catalog = database.catalog("facts_demo", None);
    Some((database, catalog))
}

#[test]
fn installed_extensions_report_schema_and_version() {
    let Some((database, catalog)) = generated("facts_ext") else {
        return;
    };
    let versions = database.query(
        "SELECT extname || ' ' || extversion FROM pg_extension \
         WHERE extname IN ('pg_trgm', 'uuid-ossp') ORDER BY extname",
    );
    let extensions = &catalog["extensions"];
    // Keyed like other object names, so a name that needs quotes is quoted.
    let names: Vec<_> = extensions.as_object().unwrap().keys().collect();
    assert_eq!(names, ["\"uuid-ossp\"", "pg_trgm", "plpgsql"]);
    for line in versions.lines() {
        let (name, version) = line.split_once(' ').unwrap();
        let key = if name == "uuid-ossp" {
            "\"uuid-ossp\"".to_string()
        } else {
            name.to_string()
        };
        assert_eq!(extensions[&key]["version"], version);
        assert_eq!(extensions[&key]["schema"], "facts_demo");
    }
    assert_eq!(extensions["plpgsql"]["schema"], "pg_catalog");
    // Extension-owned functions stay out of the schema's functions.
    assert!(catalog["functions"].as_object().unwrap().is_empty());
    // Ordering coverage carries no extension facts.
    assert!(database
        .catalog("facts_demo", Some("ordering"))
        .get("extensions")
        .is_none());
}

#[test]
fn column_collation_is_reported_only_when_it_is_not_the_type_default() {
    let Some((database, catalog)) = generated("facts_collation") else {
        return;
    };
    let columns = &catalog["tables"]["accounts"]["columns"];
    assert_eq!(columns["email"]["collation"], "pg_catalog.\"C\"");
    assert_eq!(columns["handle"]["collation"], "facts_demo.\"Fold Case\"");
    assert_eq!(columns["Slug Col"]["collation"], "pg_catalog.\"POSIX\"");
    for column in ["explicit_default", "plain", "amount", "id"] {
        assert_eq!(columns[column]["collation"], Value::Null, "{column}");
    }
    // Ordering coverage shares the column expression, so the fact is identical there.
    let ordering = database.catalog("facts_demo", Some("ordering"));
    assert_eq!(
        ordering["tables"]["accounts"]["columns"]["email"]["collation"],
        "pg_catalog.\"C\""
    );
}

#[test]
fn key_definitions_are_pg_get_constraintdef_text() {
    let Some((database, catalog)) = generated("facts_keys") else {
        return;
    };
    let accounts = &catalog["tables"]["accounts"];
    assert_eq!(
        accounts["primaryKey"],
        json!({"columns": ["tenant_id", "id"], "definition": "PRIMARY KEY (tenant_id, id)"})
    );
    let orders = &catalog["tables"]["orders"];
    assert_eq!(orders["primaryKey"]["definition"], "PRIMARY KEY (id)");
    let foreign_keys = &orders["foreignKeys"];
    let account = &foreign_keys["orders_account_fk"];
    assert_eq!(
        account["definition"],
        "FOREIGN KEY (tenant_id, account_id) REFERENCES accounts(tenant_id, id) \
         ON DELETE CASCADE DEFERRABLE INITIALLY DEFERRED"
    );
    assert_eq!(
        foreign_keys["orders_tenant_fk"]["definition"],
        "FOREIGN KEY (tenant_id, account_id) REFERENCES accounts(tenant_id, id) NOT VALID"
    );
    let live = database.query(
        "SET search_path = pg_catalog, facts_demo; \
         SELECT pg_get_constraintdef(oid) FROM pg_constraint WHERE conname = 'orders_account_fk'",
    );
    assert_eq!(account["definition"], live.trim());
    // The primary key is a shared fact; foreign keys exist only in a complete catalog.
    let ordering = database.catalog("facts_demo", Some("ordering"));
    assert_eq!(
        ordering["tables"]["accounts"]["primaryKey"]["definition"],
        "PRIMARY KEY (tenant_id, id)"
    );
    assert!(ordering["tables"]["orders"].get("foreignKeys").is_none());
}

#[test]
fn index_included_columns_are_separate_from_key_columns() {
    let Some((database, catalog)) = generated("facts_include") else {
        return;
    };
    let indexes = &catalog["tables"]["accounts"]["indexes"];
    let lookup = &indexes["accounts_lookup"];
    assert_eq!(lookup["includedColumns"], json!(["plain", "Slug Col"]));
    let key_columns: Vec<_> = lookup["keys"]
        .as_array()
        .unwrap()
        .iter()
        .map(|key| key["column"].clone())
        .collect();
    assert_eq!(key_columns, [json!("tenant_id"), Value::Null]);
    assert_eq!(indexes["accounts_email"]["includedColumns"], json!([]));
    assert_eq!(indexes["accounts_pk"]["includedColumns"], json!([]));
    let ordering = database.catalog("facts_demo", Some("ordering"));
    assert_eq!(
        ordering["tables"]["accounts"]["indexes"]["accounts_lookup"]["includedColumns"],
        json!(["plain", "Slug Col"])
    );
}

#[test]
fn hash_index_keys_report_no_ordering_support() {
    let Some((_database, catalog)) = generated("facts_hash") else {
        return;
    };
    let indexes = &catalog["tables"]["accounts"]["indexes"];
    assert_eq!(
        indexes["accounts_hash"]["keys"][0]["orderingSupported"],
        json!(false)
    );
    assert_eq!(
        indexes["accounts_lookup"]["keys"][0]["orderingSupported"],
        json!(true)
    );
}

#[test]
fn generated_facts_match_the_committed_fixture() {
    let Some((database, _)) = generated("facts_fixture") else {
        return;
    };
    let version = database.query("SHOW server_version_num");
    assert!(
        version.starts_with("18"),
        "generate on PostgreSQL 18: {version:?}"
    );
    let text = String::from_utf8(database.catalog_bytes("facts_demo", None)).unwrap();
    let name = serde_json::to_string(database.query("SELECT current_database()").trim()).unwrap();
    let field = format!("  \"currentDatabase\": {name},\n");
    assert_eq!(text.matches(&field).count(), 1);
    assert_eq!(
        text.replacen(&field, "", 1).as_bytes(),
        std::fs::read(fixtures().join("facts/schema.json")).unwrap(),
        "fixtures/postgres/catalog-generation/facts/schema.json drifted from facts/schema.sql; \
         regenerate it with `no-mistakes postgres catalog --schema facts_demo` on PostgreSQL 18"
    );
}
