const IMPLICIT_CASTS: &[(&str, &str, bool)] = &[
    ("text", "regclass", false),
    ("character varying", "regclass", false),
    (r#""char""#, "text", false),
    ("date", "timestamp without time zone", false),
    ("date", "timestamp with time zone", true),
    (
        "timestamp without time zone",
        "timestamp with time zone",
        true,
    ),
    ("time without time zone", "time with time zone", false),
    ("time without time zone", "interval", false),
    ("cidr", "inet", true),
    ("bit", "bit varying", true),
    ("bit varying", "bit", false),
    ("macaddr", "macaddr8", false),
    ("macaddr8", "macaddr", false),
    ("regproc", "regprocedure", false),
    ("regprocedure", "regproc", false),
    ("regoper", "regoperator", false),
    ("regoperator", "regoper", false),
];

pub(super) fn implicit_cast_preferred(arg: &str, param: &str) -> Option<bool> {
    if let (Some(a), Some(p)) = (numeric_rank(arg), numeric_rank(param)) {
        return (a < p).then_some(p == 5);
    }
    if is_string(arg) && is_string(param) {
        return (arg != "name" || param == "text").then_some(param == "text");
    }
    if (matches!(arg, "smallint" | "integer" | "bigint" | "oid") && is_reg(param))
        || (matches!(arg, "smallint" | "integer" | "bigint") && param == "oid")
        || (is_reg(arg) && param == "oid")
    {
        return Some(param == "oid");
    }
    IMPLICIT_CASTS
        .iter()
        .find_map(|&(from, to, preferred)| (from == arg && to == param).then_some(preferred))
}

fn numeric_rank(ty: &str) -> Option<u8> {
    match ty {
        "smallint" => Some(0),
        "integer" => Some(1),
        "bigint" => Some(2),
        "numeric" => Some(3),
        "real" => Some(4),
        "double precision" => Some(5),
        _ => None,
    }
}

fn is_reg(ty: &str) -> bool {
    matches!(
        ty,
        "regproc"
            | "regprocedure"
            | "regoper"
            | "regoperator"
            | "regclass"
            | "regtype"
            | "regconfig"
            | "regdictionary"
            | "regrole"
            | "regnamespace"
            | "regcollation"
    )
}

fn is_string(ty: &str) -> bool {
    matches!(ty, "text" | "character varying" | "character" | "name")
}

pub(super) fn is_concrete_builtin(ty: &str) -> bool {
    let scalar = ty.trim_end_matches("[]");
    numeric_rank(scalar).is_some()
        || is_string(scalar)
        || is_reg(scalar)
        || matches!(
            scalar,
            "boolean"
                | "bytea"
                | "date"
                | "timestamp without time zone"
                | "timestamp with time zone"
                | "time without time zone"
                | "time with time zone"
                | "interval"
                | "bit"
                | "bit varying"
                | "uuid"
                | "json"
                | "jsonb"
                | "xml"
                | "oid"
                | "pg_lsn"
                | "inet"
                | "cidr"
                | "macaddr"
                | "macaddr8"
                | "tsvector"
                | "tsquery"
        )
        || scalar == r#""char""#
}
