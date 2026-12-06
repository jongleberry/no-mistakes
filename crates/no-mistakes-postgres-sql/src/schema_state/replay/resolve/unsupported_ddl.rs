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
    unsupported_ddl_categories((
        &first.to_ascii_uppercase(),
        second.map(str::to_ascii_uppercase).as_deref(),
        third.map(str::to_ascii_uppercase).as_deref(),
    ))
}

fn unsupported_ddl_categories(
    head: (&str, Option<&str>, Option<&str>),
) -> Option<Vec<SchemaCoverageCategory>> {
    use SchemaCoverageCategory as Cat;
    match head {
        ("ALTER", Some("TABLE"), _)
        | ("CREATE", Some("TABLE"), _)
        | ("CREATE", Some("UNLOGGED" | "TEMP" | "TEMPORARY"), Some("TABLE"))
        | ("DROP", Some("TABLE" | "OWNED"), _) => Some(Cat::ALL.to_vec()),
        ("CREATE", Some("INDEX"), _)
        | ("CREATE", Some("UNIQUE"), Some("INDEX"))
        | ("ALTER", Some("INDEX"), _)
        | ("DROP", Some("INDEX"), _) => Some(vec![Cat::Indexes]),
        ("CREATE", Some("TRIGGER"), _)
        | ("CREATE", Some("CONSTRAINT"), Some("TRIGGER"))
        | ("ALTER", Some("TRIGGER"), _)
        | ("DROP", Some("TRIGGER"), _) => Some(vec![Cat::Triggers]),
        ("CREATE", Some("POLICY"), _)
        | ("ALTER", Some("POLICY"), _)
        | ("DROP", Some("POLICY"), _) => Some(vec![Cat::Rls]),
        _ => None,
    }
}
