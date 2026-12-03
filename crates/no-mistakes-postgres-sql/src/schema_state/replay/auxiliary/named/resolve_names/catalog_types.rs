use super::{SchemaState, SqlQualifiedName};

pub(in crate::schema_state::replay::auxiliary) fn catalog_type_is_first(
    state: &SchemaState,
    name: &SqlQualifiedName,
) -> bool {
    catalog_type_exists(&name.name)
        && match name.schema.as_deref() {
            Some(schema) => schema == "pg_catalog",
            None => state
                .search_path
                .iter()
                .position(|schema| schema == "pg_catalog")
                .is_none_or(|position| {
                    state.search_path[..position]
                        .iter()
                        .all(|schema| schema == "pg_temp")
                }),
        }
}

pub(super) fn catalog_type_exists(name: &str) -> bool {
    builtin_catalog_type(name) || crate::migration::pg_catalog_type_alias(name).is_some()
}

pub(super) fn builtin_catalog_type(name: &str) -> bool {
    matches!(
        name,
        "text"
            | "bool"
            | "boolean"
            | "bytea"
            | "bpchar"
            | "character"
            | "varchar"
            | "character varying"
            | "name"
            | "int2"
            | "int4"
            | "int8"
            | "smallint"
            | "integer"
            | "bigint"
            | "float4"
            | "float8"
            | "real"
            | "double precision"
            | "numeric"
            | "date"
            | "timestamp"
            | "timestamptz"
            | "time"
            | "timetz"
            | "interval"
            | "bit"
            | "varbit"
            | "uuid"
            | "json"
            | "jsonb"
            | "xml"
            | "oid"
            | "pg_lsn"
            | "regclass"
            | "regtype"
            | "inet"
            | "cidr"
            | "macaddr"
            | "macaddr8"
            | "tsvector"
            | "tsquery"
    )
}
