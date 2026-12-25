use super::{pinned_columns, rejects_null};
use no_mistakes_postgres_engine::catalog::CatalogCheck;
use no_mistakes_postgres_engine::statements::{
    SqlBoundItem, SqlBoundItemKind, SqlBoundPin, SqlPinSource,
};
use no_mistakes_postgres_engine::{parse_postgres_expression, CatalogTable, SchemaCatalog};

const TABLE: &str = r#"{"formatVersion":2,"coverage":"complete","tables":{"t":{"columns":{
    "name":{"dataType":"text","nullable":true},
    "label":{"dataType":"character varying(64)","nullable":true},
    "folded":{"dataType":"citext","nullable":true},
    "span":{"dataType":"int4range","nullable":true}}}}}"#;

fn table(check: &str, validated: bool) -> CatalogTable {
    let catalog = SchemaCatalog::from_json(TABLE).unwrap();
    let mut table = catalog.table("t").unwrap().clone();
    table.check_constraints = vec![CatalogCheck {
        name: "c".to_string(),
        definition: check.to_string(),
        validated,
    }];
    table
}

fn pin(expression: &str) -> SqlBoundPin {
    SqlBoundPin {
        alternative: None,
        column: String::new(),
        unqualified_candidate: false,
        expression: Some(parse_postgres_expression(expression).unwrap()),
        source: SqlPinSource::Value,
        null_safe: false,
        reads: Vec::new(),
        qualified_reads: Vec::new(),
        peer_column: None,
        single_value: false,
    }
}

fn pinned(expression: &str, check: &str, validated: bool) -> Option<String> {
    let mut item = SqlBoundItem::new(SqlBoundItemKind::Table("t".to_string()), None, (1, 1));
    item.pins = vec![pin(expression)];
    pinned_columns(&item, &table(check, validated)).remove(0)
}

#[test]
fn a_check_makes_the_folded_column_equal_to_the_column() {
    for (expression, check) in [
        ("lower(name)", "CHECK (name = lower(name))"),
        ("lower(name)", "CHECK (pg_catalog.lower(name) = name)"),
        (
            "lower(name::text)",
            "CHECK ((name = lower(name)) AND (name <> ''))",
        ),
        ("upper(name)", "CHECK (name = upper(name))"),
        ("btrim(name)", "CHECK (name = btrim(name))"),
    ] {
        assert_eq!(pinned(expression, check, true).as_deref(), Some("name"));
    }
    let stored = "CHECK ((label)::text = lower((label)::text))";
    assert_eq!(
        pinned("lower(label)", stored, true).as_deref(),
        Some("label")
    );
}

#[test]
fn any_other_check_leaves_the_column_open() {
    for check in [
        "CHECK (name = upper(name))",
        "CHECK (name = lower(label))",
        "CHECK (name = lower(name) OR name = 'A')",
        "CHECK (NOT (name = lower(name)))",
        "CHECK (name <> lower(name))",
        "CHECK (name = lower(name)) NOT ENFORCED",
        "CHECK (name = app.lower(name))",
        "CHECK (name::varchar(3) = lower(name))",
        "CHECK (name = lower(name::varchar(3)))",
        "CHECK (name = lower(name) COLLATE \"C\")",
        "CHECK (length(name) > 1)",
        "UNIQUE (name)",
        "CHECK (",
        "'",
    ] {
        assert_eq!(pinned("lower(name)", check, true), None, "{check}");
    }
    assert_eq!(
        pinned("lower(name)", "CHECK (name = lower(name))", false),
        None
    );
    assert_eq!(
        pinned("name || 'a'", "CHECK (name = lower(name))", true),
        None
    );
    let folded = "CHECK (folded = lower(folded))";
    assert_eq!(pinned("lower(folded)", folded, true), None);
}

#[test]
fn equality_on_a_strict_call_rejects_null() {
    let table = table("CHECK (true)", true);
    for (expression, column, expected) in [
        ("lower(name)", "name", true),
        ("name::text", "name", true),
        ("lower(label::text)", "label", true),
        ("lower(name)", "label", false),
        ("coalesce(name, '')", "name", false),
        ("lower(span)", "span", false),
    ] {
        let mut pin = pin(expression);
        assert_eq!(rejects_null(&pin, column, &table), expected, "{expression}");
        pin.null_safe = true;
        assert!(!rejects_null(&pin, column, &table), "{expression}");
    }
}
