use super::SchemaCoverageCategory;
use crate::types::SqlUnanalyzableStatement;

pub(in crate::schema_state::replay) fn unanalyzable_may_create_relation(
    stmt: &SqlUnanalyzableStatement,
) -> bool {
    let Some(categories) = unanalyzable_categories(stmt) else {
        return false;
    };
    let creates_index = stmt.valid_unsupported && is_create_index(&stmt.head);
    if !creates_index && !categories.contains(&SchemaCoverageCategory::Columns) {
        return false;
    }
    !(stmt.valid_unsupported
        && stmt
            .head
            .split_whitespace()
            .next()
            .is_some_and(|word| word.eq_ignore_ascii_case("DROP")))
}

pub(in crate::schema_state::replay) fn unanalyzable_creates_temp_only(
    stmt: &SqlUnanalyzableStatement,
) -> bool {
    let mut words = stmt.head.split_whitespace().map(str::to_ascii_uppercase);
    words.next().as_deref() == Some("CREATE")
        && matches!(words.next().as_deref(), Some("TEMP" | "TEMPORARY"))
        && words.next().as_deref() == Some("TABLE")
}

fn is_create_index(head: &str) -> bool {
    let mut words = head.split_whitespace().map(str::to_ascii_uppercase);
    if words.next().as_deref() != Some("CREATE") {
        return false;
    }
    match words.next().as_deref() {
        Some("INDEX") => true,
        Some("UNIQUE") => words.next().as_deref() == Some("INDEX"),
        _ => false,
    }
}

pub(super) fn unanalyzable_categories(
    stmt: &SqlUnanalyzableStatement,
) -> Option<Vec<SchemaCoverageCategory>> {
    use SchemaCoverageCategory as Cat;
    if !stmt.valid_unsupported {
        return Some(Cat::ALL.to_vec());
    }
    let mut words = stmt.head.split_whitespace();
    let (Some(first), second, third) = (words.next(), words.next(), words.next()) else {
        return None;
    };
    let first_upper = first.to_ascii_uppercase();
    let second_upper = second.map(str::to_ascii_uppercase);
    if first_upper == "DROP" && second_upper.as_deref() == Some("ROUTINE") && stmt.cascade_drop {
        return Some(Cat::ALL.to_vec());
    }
    unsupported_ddl_categories((
        &first_upper,
        second_upper.as_deref(),
        third.map(str::to_ascii_uppercase).as_deref(),
    ))
}

fn unsupported_ddl_categories(
    head: (&str, Option<&str>, Option<&str>),
) -> Option<Vec<SchemaCoverageCategory>> {
    use SchemaCoverageCategory as Cat;
    let object = ddl_object(head)?;
    let categories: &[Cat] = match object {
        "TABLE" => &Cat::ALL,
        "INDEX" => &[Cat::Indexes],
        "TRIGGER" => &[Cat::Triggers],
        "POLICY" => &[Cat::Rls],
        _ => return None,
    };
    Some(categories.to_vec())
}

fn ddl_object<'a>(head: (&str, Option<&'a str>, Option<&'a str>)) -> Option<&'a str> {
    match head {
        ("ALTER", Some("SCHEMA"), _) | ("DROP", Some("OWNED"), _) => Some("TABLE"),
        ("CREATE", Some("UNLOGGED" | "TEMP" | "TEMPORARY"), Some("TABLE"))
        | ("CREATE", Some("UNIQUE"), Some("INDEX"))
        | ("CREATE", Some("CONSTRAINT"), Some("TRIGGER")) => head.2,
        ("CREATE" | "ALTER" | "DROP", object, _) => object,
        _ => None,
    }
}
