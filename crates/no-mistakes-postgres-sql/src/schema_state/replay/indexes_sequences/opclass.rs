use crate::schema_state::SchemaColumn;

const DEFAULT_BTREE_OPCLASSES: &[(&str, &str)] = &[
    ("smallint", "int2_ops"),
    ("integer", "int4_ops"),
    ("bigint", "int8_ops"),
    ("real", "float4_ops"),
    ("double precision", "float8_ops"),
    ("numeric", "numeric_ops"),
    ("boolean", "bool_ops"),
    ("text", "text_ops"),
    ("character varying", "text_ops"),
    ("character", "bpchar_ops"),
    ("bpchar", "bpchar_ops"),
    ("\"char\"", "char_ops"),
    ("bytea", "bytea_ops"),
    ("uuid", "uuid_ops"),
    ("date", "date_ops"),
    ("time without time zone", "time_ops"),
    ("time with time zone", "timetz_ops"),
    ("timestamp without time zone", "timestamp_ops"),
    ("timestamp with time zone", "timestamptz_ops"),
    ("interval", "interval_ops"),
    ("jsonb", "jsonb_ops"),
    ("oid", "oid_ops"),
    ("oidvector", "oidvector_ops"),
    ("inet", "inet_ops"),
    ("cidr", "inet_ops"),
    ("macaddr", "macaddr_ops"),
    ("macaddr8", "macaddr8_ops"),
    ("bit", "bit_ops"),
    ("\"bit\"", "bit_ops"),
    ("bit varying", "varbit_ops"),
    ("money", "money_ops"),
    ("name", "name_ops"),
    ("pg_lsn", "pg_lsn_ops"),
    ("tid", "tid_ops"),
    ("tsvector", "tsvector_ops"),
    ("tsquery", "tsquery_ops"),
    ("xid8", "xid8_ops"),
    ("int4range", "range_ops"),
    ("int8range", "range_ops"),
    ("numrange", "range_ops"),
    ("tsrange", "range_ops"),
    ("tstzrange", "range_ops"),
    ("daterange", "range_ops"),
    ("int4multirange", "multirange_ops"),
    ("int8multirange", "multirange_ops"),
    ("nummultirange", "multirange_ops"),
    ("tsmultirange", "multirange_ops"),
    ("tstzmultirange", "multirange_ops"),
    ("datemultirange", "multirange_ops"),
    ("record", "record_ops"),
];

/// Whether `opclass` names PostgreSQL's built-in default B-tree operator class for `column`.
pub(super) fn is_default_btree_opclass(column: &SchemaColumn, opclass: &str) -> bool {
    let Some(name) = builtin_opclass_name(opclass) else {
        return false;
    };
    if column.data_type.ends_with("[]") {
        return name == "array_ops";
    }
    if column.enum_type.is_some() {
        return name == "enum_ops";
    }
    let normalized = strip_modifiers(&column.data_type);
    let base = if normalized.starts_with("interval") {
        "interval"
    } else {
        normalized.as_str()
    };
    DEFAULT_BTREE_OPCLASSES
        .iter()
        .find_map(|&(data_type, default_op)| (data_type == base).then_some(default_op))
        == Some(name)
}

fn builtin_opclass_name(opclass: &str) -> Option<&str> {
    match opclass.split_once('.') {
        Some(("pg_catalog", name)) => Some(name),
        Some(_) => None,
        None => Some(opclass),
    }
}

fn strip_modifiers(data_type: &str) -> String {
    match data_type
        .split_once('(')
        .and_then(|(head, tail)| tail.split_once(')').map(|(_, after)| (head, after)))
    {
        Some((head, after)) => format!("{}{}", head.trim_end(), after),
        None => data_type.to_string(),
    }
}
