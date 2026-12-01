use super::super::fragment_ast;
use crate::fx::FxHashSet;
use no_mistakes_postgres_sql::parse::parse_postgres_sql;

/// Lines whose stars only the narrowing rules remove, when `sql`, the pieces of
/// one builder joined in order, parses as a statement. Opaque holes are
/// whitespace, `sql_placeholder_N` markers may be dropped, and a clause left
/// open at the end may be closed with `TRUE`.
pub(in super::super) fn narrowed_star_lines(sql: &str) -> Option<FxHashSet<usize>> {
    let stripped = strip_placeholders(sql);
    let statements = [
        sql.to_string(),
        format!("{sql} TRUE"),
        stripped.clone(),
        format!("{stripped} TRUE"),
    ]
    .iter()
    .find_map(|text| {
        parse_postgres_sql(text)
            .ok()
            .filter(|statements| !statements.is_empty())
    })?;
    let lines = |narrow| {
        let mut stars = Vec::new();
        fragment_ast::collect_statements_with(&statements, false, narrow, &mut stars);
        stars
            .into_iter()
            .filter(|star| star.within_function.is_none())
            .map(|star| star.line)
            .collect::<FxHashSet<_>>()
    };
    let kept = lines(true);
    Some(lines(false).difference(&kept).copied().collect())
}

fn strip_placeholders(sql: &str) -> String {
    const MARKER: &str = "sql_placeholder_";
    let is_ident = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    let bytes = sql.as_bytes();
    let mut out = String::with_capacity(sql.len());
    let mut copied = 0;
    while let Some(found) = sql[copied..].find(MARKER) {
        let start = copied + found;
        let digits = bytes[start + MARKER.len()..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        let end = start + MARKER.len() + digits;
        let standalone = digits > 0
            && (start == 0 || !is_ident(bytes[start - 1]))
            && bytes.get(end).is_none_or(|byte| !is_ident(*byte));
        out.push_str(&sql[copied..if standalone { start } else { end }]);
        copied = end;
    }
    out.push_str(&sql[copied..]);
    out
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests {
    use super::*;

    #[test]
    fn placeholders_are_dropped_only_as_whole_words() {
        assert_eq!(
            strip_placeholders("WHERE a = b sql_placeholder_12) x sql_placeholder_ my_sql_placeholder_3"),
            "WHERE a = b ) x sql_placeholder_ my_sql_placeholder_3"
        );
    }

    #[test]
    fn narrowing_follows_the_joined_statement() {
        let lines = |sql: &str| narrowed_star_lines(sql).map(|lines| lines.into_iter().collect::<Vec<_>>());
        assert_eq!(
            lines("SELECT c.id FROM o JOIN LATERAL (SELECT * FROM users c sql_placeholder_1) c ON"),
            Some(vec![1])
        );
        assert_eq!(
            lines("SELECT c.* FROM o JOIN LATERAL (SELECT * FROM users c) c ON TRUE"),
            Some(vec![])
        );
        assert_eq!(lines("SELECT * FROM users u JOIN ("), None);
    }
}
