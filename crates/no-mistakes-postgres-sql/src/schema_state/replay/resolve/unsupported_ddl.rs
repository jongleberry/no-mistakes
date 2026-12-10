use super::SchemaCoverageCategory;
use crate::types::SqlUnanalyzableStatement;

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

/// Whether a recognized unsupported statement can change which routines exist.
pub(super) fn drops_routine_inventory(stmt: &SqlUnanalyzableStatement) -> bool {
    if !stmt.valid_unsupported {
        return false;
    }
    let mut words = stmt.head.split_whitespace();
    let (Some(first), Some(second)) = (words.next(), words.next()) else {
        return false;
    };
    first.eq_ignore_ascii_case("DROP")
        && (second.eq_ignore_ascii_case("OWNED") || second.eq_ignore_ascii_case("ROUTINE"))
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
