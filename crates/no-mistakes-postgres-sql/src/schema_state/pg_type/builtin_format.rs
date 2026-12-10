// Recognize builtin types in `format_type` spellings, as saved catalogs and
// normalized replay both render them. An unrecognized name is not proof of a
// user-defined type; callers must treat it as unknown either way.
#[doc(hidden)]
pub fn is_builtin_format_type(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let mut base = String::with_capacity(lower.len());
    let mut depth = 0usize;
    for character in lower.chars() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => base.push(character),
            _ => {}
        }
    }
    matches!(
        base.trim(),
        "smallint"
            | "integer"
            | "bigint"
            | "real"
            | "double precision"
            | "boolean"
            | "text"
            | "bytea"
            | "uuid"
            | "json"
            | "jsonb"
            | "date"
            | "character varying"
            | "character"
            | "bit"
            | "bit varying"
            | "numeric"
            | "timestamp"
            | "timestamp with time zone"
            | "timestamp without time zone"
            | "time"
            | "time with time zone"
            | "time without time zone"
            | "interval"
            | "inet"
            | "cidr"
            | "macaddr"
            | "macaddr8"
            | "money"
            | "xml"
            | "oid"
            | "name"
            | "point"
            | "line"
            | "lseg"
            | "box"
            | "path"
            | "polygon"
            | "circle"
            | "tsvector"
            | "tsquery"
            | "jsonpath"
            | "pg_lsn"
            | "int4range"
            | "int8range"
            | "numrange"
            | "tsrange"
            | "tstzrange"
            | "daterange"
            | "int4multirange"
            | "int8multirange"
            | "nummultirange"
            | "tsmultirange"
            | "tstzmultirange"
            | "datemultirange"
    )
}
