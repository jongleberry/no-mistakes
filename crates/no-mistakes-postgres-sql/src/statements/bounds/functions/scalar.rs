use crate::idents::ident_key;
use sqlparser::ast::ObjectName;

/// Explicit scalar contracts shared with migration and value analysis.
#[rustfmt::skip]
pub const SCALAR: &[&str] = &[
    "abs",
    "acos",
    "array_append",
    "array_cat",
    "array_length",
    "array_ndims",
    "array_position",
    "array_positions",
    "array_prepend",
    "array_remove",
    "array_replace",
    "array_to_string",
    "asin",
    "atan",
    "atan2",
    "btrim",
    "cardinality",
    "ceil",
    "ceiling",
    "char_length",
    "character_length",
    "clock_timestamp",
    "concat",
    "concat_ws",
    "cos",
    "date_part",
    "date_trunc",
    "decode",
    "encode",
    "exp",
    "floor",
    "format",
    "gen_random_uuid",
    "json_array_length",
    "json_build_array",
    "json_build_object",
    "json_extract_path",
    "json_extract_path_text",
    "json_typeof",
    "jsonb_array_length",
    "jsonb_build_array",
    "jsonb_build_object",
    "jsonb_extract_path",
    "jsonb_extract_path_text",
    "jsonb_typeof",
    "left",
    "length",
    "ln",
    "log",
    "lower",
    "lpad",
    "ltrim",
    "make_interval",
    "md5",
    "now",
    "octet_length",
    "pg_backend_pid",
    "pg_column_size",
    "pg_typeof",
    "power",
    "quote_ident",
    "quote_literal",
    "quote_nullable",
    "regexp_count",
    "regexp_instr",
    "regexp_match",
    "regexp_replace",
    "regexp_substr",
    "repeat",
    "replace",
    "reverse",
    "right",
    "round",
    "rpad",
    "rtrim",
    "sign",
    "sin",
    "split_part",
    "sqrt",
    "starts_with",
    "statement_timestamp",
    "string_to_array",
    "strpos",
    "substr",
    "substring",
    "tan",
    "to_char",
    "to_date",
    "to_json",
    "to_jsonb",
    "to_number",
    "to_timestamp",
    "transaction_timestamp",
    "translate",
    "trunc",
    "upper",
    "uuid_extract_timestamp",
    "uuid_extract_version",
];

/// SQL datetime keywords. PostgreSQL parses them as calls, and they are absent from pg_proc.
#[rustfmt::skip]
pub(super) const DATETIME_KEYWORDS: &[&str] = &[
    "current_date",
    "current_time",
    "current_timestamp",
    "localtime",
    "localtimestamp",
];

/// Unquoted unqualified keyword. A quoted or schema-qualified spelling is an ordinary call.
pub(crate) fn is_datetime_keyword(name: &ObjectName) -> bool {
    let [sqlparser::ast::ObjectNamePart::Identifier(ident)] = name.0.as_slice() else {
        return false;
    };
    ident.quote_style.is_none() && DATETIME_KEYWORDS.contains(&ident_key(ident).as_str())
}

/// A built-in this crate inventories: any `pg_catalog` call, SQL datetime keyword, or a bare
/// scalar, set-returning or aggregate name that resolves to `pg_catalog` on every supported
/// server version.
pub(crate) fn is_inventoried_builtin(name: &ObjectName) -> bool {
    use super::{builtin, pg_catalog_qualified, AGGREGATES, LATER_SCALAR, POSTGRES_18_SCALAR};
    is_datetime_keyword(name)
        || pg_catalog_qualified(name)
        || (builtin(name, SCALAR)
            && !builtin(name, LATER_SCALAR)
            && !builtin(name, POSTGRES_18_SCALAR))
        || builtin(name, super::SET_RETURNING)
        || builtin(name, AGGREGATES)
}

/// Called after ruling out set-returning overloads. The ordinary-function
/// catalog alone cannot distinguish scalar calls from set-returning calls.
pub(super) fn catalog_projection(name: &ObjectName) -> bool {
    use crate::statements::keyed_lookups::builtins::catalog_function_known;
    let qualified = super::pg_catalog_qualified(name);
    (qualified || name.0.len() == 1)
        && crate::idents::object_name_ident(name)
            .is_some_and(|ident| catalog_function_known(&ident_key(ident), qualified))
}
