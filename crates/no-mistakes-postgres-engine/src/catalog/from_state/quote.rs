pub(super) fn format_relation_key(
    schema: &str,
    name: &str,
    selected_schema: Option<&str>,
) -> String {
    let bare = pg_quote_ident(name);
    match selected_schema {
        Some(_) => bare,
        None if schema == "public" => bare,
        None => format!("{}.{bare}", pg_quote_ident(schema)),
    }
}

pub(super) fn format_reference(
    ref_schema: &str,
    ref_name: &str,
    owner_schema: &str,
    selected_schema: Option<&str>,
) -> String {
    let bare = pg_quote_ident(ref_name);
    let same = selected_schema.map_or(ref_schema == owner_schema, |s| ref_schema == s);
    if same {
        bare
    } else {
        format!("{}.{bare}", pg_quote_ident(ref_schema))
    }
}

pub(super) fn pg_quote_ident(ident: &str) -> String {
    let safe_simple = !ident.is_empty()
        && (ident.as_bytes()[0].is_ascii_lowercase() || ident.as_bytes()[0] == b'_')
        && ident
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'$')
        && !is_reserved_pg_keyword(ident);
    if safe_simple {
        ident.to_string()
    } else {
        format!("\"{}\"", ident.replace('"', "\"\""))
    }
}

fn is_reserved_pg_keyword(ident: &str) -> bool {
    matches!(
        ident,
        "all"
            | "analyse"
            | "analyze"
            | "and"
            | "any"
            | "array"
            | "as"
            | "asc"
            | "asymmetric"
            | "both"
            | "case"
            | "cast"
            | "check"
            | "collate"
            | "column"
            | "constraint"
            | "create"
            | "current_catalog"
            | "current_date"
            | "current_role"
            | "current_time"
            | "current_timestamp"
            | "current_user"
            | "default"
            | "deferrable"
            | "desc"
            | "distinct"
            | "do"
            | "else"
            | "end"
            | "except"
            | "false"
            | "fetch"
            | "for"
            | "foreign"
            | "from"
            | "grant"
            | "group"
            | "having"
            | "in"
            | "initially"
            | "intersect"
            | "into"
            | "lateral"
            | "leading"
            | "limit"
            | "localtime"
            | "localtimestamp"
            | "not"
            | "null"
            | "offset"
            | "on"
            | "only"
            | "or"
            | "order"
            | "placing"
            | "primary"
            | "references"
            | "returning"
            | "select"
            | "session_user"
            | "some"
            | "symmetric"
            | "system_user"
            | "table"
            | "then"
            | "to"
            | "trailing"
            | "true"
            | "union"
            | "unique"
            | "user"
            | "using"
            | "variadic"
            | "when"
            | "where"
            | "window"
            | "with"
    )
}
