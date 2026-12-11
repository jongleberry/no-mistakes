use no_mistakes_postgres_sql::idents::pg_quote_ident;
use no_mistakes_postgres_sql::schema_state::is_catalog_builtin_type_name;

pub(in crate::catalog) fn format_relation_key(
    schema: &str,
    name: &str,
    selected_schema: Option<&str>,
) -> String {
    let bare = pg_quote_ident(name);
    match selected_schema {
        Some(_) => bare,
        None => format!("{}.{bare}", pg_quote_ident(schema)),
    }
}

pub(in crate::catalog) fn format_reference(
    ref_schema: &str,
    ref_name: &str,
    selected_schema: Option<&str>,
) -> String {
    let bare = pg_quote_ident(ref_name);
    match selected_schema {
        Some(selected) if ref_schema == selected => bare,
        _ => format!("{}.{bare}", pg_quote_ident(ref_schema)),
    }
}

pub(in crate::catalog) fn format_type_reference(
    ref_schema: &str,
    ref_name: &str,
    selected_schema: Option<&str>,
) -> String {
    let visible = !is_catalog_builtin_type_name(ref_name);
    format_reference(ref_schema, ref_name, selected_schema.filter(|_| visible))
}
