use super::{array_element, format_function_type, format_pg_type, is_serial_type, lookup_name};
use crate::parse::parse_postgres_sql;
use crate::schema_state::{SchemaColumn, SqlQualifiedName};
use sqlparser::ast::{
    ArrayElemTypeDef, DataType, Ident, ObjectName, ObjectNamePart, Statement, TimezoneInfo,
};

fn parsed_column_type(sql: &str) -> DataType {
    let Statement::CreateTable(create) = &parse_postgres_sql(sql).unwrap()[0] else {
        panic!("expected CREATE TABLE");
    };
    create.columns[0].data_type.clone()
}

fn custom_name(parts: &[Ident]) -> DataType {
    DataType::Custom(
        ObjectName(
            parts
                .iter()
                .cloned()
                .map(ObjectNamePart::Identifier)
                .collect(),
        ),
        Vec::new(),
    )
}

fn qname(schema: Option<&str>, name: &str) -> Option<SqlQualifiedName> {
    Some(SqlQualifiedName {
        schema: schema.map(Into::into),
        name: name.into(),
    })
}

#[test]
fn format_function_type_handles_builtins_arrays_and_catalog_aliases() {
    let custom_pg = |name: Ident| custom_name(&[Ident::new("pg_catalog"), name]);
    assert_eq!(
        format_function_type(&parsed_column_type("CREATE TABLE t (c character(4))")),
        "character"
    );
    assert_eq!(
        format_function_type(&parsed_column_type("CREATE TABLE t (c varchar(8))")),
        "character varying"
    );
    assert_eq!(
        format_function_type(&parsed_column_type("CREATE TABLE t (c bit(2))")),
        "bit"
    );
    assert_eq!(
        format_function_type(&parsed_column_type("CREATE TABLE t (c bit varying(4))")),
        "bit varying"
    );
    assert_eq!(
        format_function_type(&parsed_column_type("CREATE TABLE t (c numeric(10, 2))")),
        "numeric"
    );
    assert_eq!(
        format_function_type(&parsed_column_type("CREATE TABLE t (c timestamptz)")),
        "timestamp with time zone"
    );
    assert_eq!(
        format_function_type(&parsed_column_type(
            "CREATE TABLE t (c time(3) with time zone)"
        )),
        "time with time zone"
    );
    assert_eq!(
        format_function_type(&parsed_column_type("CREATE TABLE t (c interval)")),
        "interval"
    );
    assert_eq!(
        format_function_type(&parsed_column_type("CREATE TABLE t (c integer[][])")),
        "integer[]"
    );
    let nested_pg_array = DataType::Array(ArrayElemTypeDef::SquareBracket(
        Box::new(custom_pg(Ident::new("_int4"))),
        None,
    ));
    assert_eq!(format_function_type(&nested_pg_array), "integer[]");
    assert_eq!(
        format_function_type(&custom_pg(Ident::new("bpchar"))),
        "character"
    );
    assert_eq!(
        format_function_type(&custom_pg(Ident::new("char"))),
        r#""char""#
    );
    assert_eq!(
        format_function_type(&custom_pg(Ident::new("varbit"))),
        "bit varying"
    );
    assert_eq!(
        format_function_type(&custom_pg(Ident::new("timestamp"))),
        "timestamp without time zone"
    );
    assert_eq!(
        format_function_type(&custom_pg(Ident::new("time"))),
        "time without time zone"
    );
    assert_eq!(format_function_type(&custom_pg(Ident::new("uuid"))), "uuid");
    assert_eq!(
        format_function_type(&custom_name(&[Ident::new("custom_enum")])),
        "custom_enum"
    );
    assert_eq!(
        format_function_type(&custom_name(&[Ident::new("app"), Ident::new("status")])),
        "app.status"
    );
}

#[test]
fn lookup_name_maps_numeric_timetz_and_custom_types() {
    assert_eq!(lookup_name(&DataType::Int2(None)), qname(None, "int2"));
    assert_eq!(lookup_name(&DataType::Int4(None)), qname(None, "int4"));
    assert_eq!(lookup_name(&DataType::Int8(None)), qname(None, "int8"));
    assert_eq!(lookup_name(&DataType::Float4), qname(None, "float4"));
    assert_eq!(lookup_name(&DataType::Float8), qname(None, "float8"));
    assert_eq!(
        lookup_name(&DataType::Time(None, TimezoneInfo::Tz)),
        qname(None, "timetz")
    );
    assert_eq!(
        lookup_name(&DataType::Array(ArrayElemTypeDef::SquareBracket(
            Box::new(DataType::Text),
            None,
        ))),
        qname(None, "text")
    );
    assert_eq!(
        lookup_name(&custom_name(&[Ident::new("app"), Ident::new("role")])),
        qname(Some("app"), "role")
    );
    assert_eq!(lookup_name(&custom_name(&[Ident::new("serial")])), None);
}

#[test]
fn schema_column_defaults_local_when_omitted_in_json() {
    let column: SchemaColumn = serde_json::from_str(
        r#"{"name":"id","data_type":"integer","nullable":false,"default_expression":null,"generated":null,"generated_expression":null,"identity":null,"comment":null,"comment_provenance":null,"provenance":{"file":"01.sql","line":1}}"#,
    )
    .unwrap();
    assert!(column.local);
}

#[test]
fn format_pg_type_and_is_serial_type_cover_core_pg_type_helpers() {
    let serial = custom_name(&[Ident::new("serial")]);
    assert!(is_serial_type(&serial));
    assert_eq!(format_pg_type(&serial), "integer");
    let array = DataType::Array(ArrayElemTypeDef::SquareBracket(
        Box::new(DataType::Text),
        None,
    ));
    assert_eq!(array_element(&array), Some(&DataType::Text));
    assert_eq!(format_pg_type(&array), "text[]");
}

#[test]
fn format_pg_type_normalizes_pg_catalog_builtins_with_and_without_modifiers() {
    for (sql, expected) in [
        ("CREATE TABLE t (c pg_catalog.char)", r#""char""#),
        ("CREATE TABLE t (c pg_catalog.bit)", r#""bit""#),
        ("CREATE TABLE t (c pg_catalog.varbit)", "bit varying"),
        ("CREATE TABLE t (c pg_catalog.numeric)", "numeric"),
        (
            "CREATE TABLE t (c pg_catalog.timestamp(3))",
            "timestamp(3) without time zone",
        ),
        (
            "CREATE TABLE t (c pg_catalog.timestamptz)",
            "timestamp with time zone",
        ),
        (
            "CREATE TABLE t (c pg_catalog.time)",
            "time without time zone",
        ),
        (
            "CREATE TABLE t (c pg_catalog.timetz(2))",
            "time(2) with time zone",
        ),
        ("CREATE TABLE t (c pg_catalog.varchar)", "character varying"),
        ("CREATE TABLE t (c pg_catalog._int4[])", "integer[]"),
        (
            "CREATE TABLE t (c pg_catalog.not_a_builtin)",
            "pg_catalog.not_a_builtin",
        ),
    ] {
        assert_eq!(format_pg_type(&parsed_column_type(sql)), expected, "{sql}");
    }
}
