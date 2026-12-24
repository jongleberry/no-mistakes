use super::SchemaCoverageCategory;
use crate::types::{SqlUnanalyzableStatement, SqlUnreadColumnScope};

pub(super) fn unanalyzable_categories(
    stmt: &SqlUnanalyzableStatement,
) -> Option<Vec<SchemaCoverageCategory>> {
    use SchemaCoverageCategory as Cat;
    if stmt.column_scope == SqlUnreadColumnScope::Nothing {
        return None;
    }
    if !stmt.valid_unsupported {
        return Some(Cat::ALL.to_vec());
    }
    let mut words = stmt.head.split_whitespace();
    let (Some(first), second, third) = (words.next(), words.next(), words.next()) else {
        return None;
    };
    let first_upper = first.to_ascii_uppercase();
    let second_upper = second.map(str::to_ascii_uppercase);
    if stmt.cascade_drop && stmt.drop_routine {
        return Some(Cat::ALL.to_vec());
    }
    unsupported_ddl_categories((
        &first_upper,
        second_upper.as_deref(),
        third.map(str::to_ascii_uppercase).as_deref(),
    ))
}

/// Whether a failed statement is identifiable as a routine declaration from
/// its first keywords. A parse failure leaves the body — and therefore the
/// definition duplicate-body checks compare — invisible to replay, so strict
/// routine evidence must treat the statement as a routine scope even though
/// no schema event exists for it.
pub(super) fn declares_routine(head: &str) -> bool {
    let mut words = head.split_whitespace();
    if !words
        .next()
        .is_some_and(|word| word.eq_ignore_ascii_case("CREATE"))
    {
        return false;
    }
    let mut keyword = words.next();
    if keyword.is_some_and(|word| word.eq_ignore_ascii_case("OR"))
        && words
            .next()
            .is_some_and(|word| word.eq_ignore_ascii_case("REPLACE"))
    {
        keyword = words.next();
    }
    keyword.is_some_and(|word| {
        word.eq_ignore_ascii_case("FUNCTION") || word.eq_ignore_ascii_case("PROCEDURE")
    })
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
