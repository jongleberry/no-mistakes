use super::super::{exemptions, fingerprint_call, NonTsLanguage};
use super::line_comments;
use no_mistakes_postgres_engine::prepared::{csharp_sql, swift_sql};
use std::path::Path;

#[test]
fn adapter_trees_supply_exemptions_and_call_tokens() {
    let cs = "// no-mistakes-unanalyzable: dynamic\ncmd.ExecuteReader(/* c */);";
    let sw = "// no-mistakes-unanalyzable: dynamic\nconn.query(sql /* c */)";
    for (path, source, tree, tokens) in [
        (
            "a.cs",
            cs,
            csharp_sql::extract_with_tree(cs).unwrap().1,
            vec!["cmd", ".", "ExecuteReader", "(", ")"],
        ),
        (
            "a.swift",
            sw,
            swift_sql::extract_with_tree(sw).unwrap().1,
            vec!["conn", ".", "query", "(", "sql", ")"],
        ),
    ] {
        let language = NonTsLanguage::from_path(Path::new(path), Some(&tree));
        let start = source.find('\n').unwrap() + 1;
        assert_eq!(line_comments(source, &tree), [((0, start as u32 - 1), 2)]);
        assert_eq!(
            fingerprint_call(
                source[start..].trim_end_matches(';'),
                start as u32,
                language,
                None
            ),
            no_mistakes_core::check_ratchet::fingerprint(tokens)
        );
        assert_eq!(
            exemptions(source, language).get(&2).map(String::as_str),
            Some("dynamic")
        );
    }
}
