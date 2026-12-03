use super::SchemaCoverageCategory;

pub(super) fn unsupported_ddl_categories(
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
        ("CREATE", Some("UNLOGGED" | "TEMP" | "TEMPORARY"), Some("TABLE"))
        | ("CREATE", Some("UNIQUE"), Some("INDEX"))
        | ("CREATE", Some("CONSTRAINT"), Some("TRIGGER")) => head.2,
        ("CREATE" | "ALTER" | "DROP", object, _) => object,
        _ => None,
    }
}
