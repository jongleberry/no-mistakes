use super::SchemaCoverageCategory;

pub(super) fn unsupported_ddl_categories(
    head: (&str, Option<&str>, Option<&str>),
) -> Option<Vec<SchemaCoverageCategory>> {
    use SchemaCoverageCategory as Cat;
    match head {
        ("ALTER", Some("TABLE"), _)
        | ("CREATE", Some("TABLE"), _)
        | ("CREATE", Some("UNLOGGED" | "TEMP" | "TEMPORARY"), Some("TABLE"))
        | ("DROP", Some("TABLE"), _) => Some(Cat::ALL.to_vec()),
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
