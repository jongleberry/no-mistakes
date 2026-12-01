use super::super::fragment_ast;
use super::super::fragment_ast::FragmentStar;
use crate::fx::FxHashMap;
use no_mistakes_postgres_sql::parse::parse_postgres_sql;

/// Identity of a star in a joined statement: its line and what it resolves to.
pub(in super::super) type StarKey = (usize, Option<String>, Option<String>, Option<String>, bool);

pub(in super::super) fn star_key(star: &FragmentStar) -> StarKey {
    (
        star.line,
        star.relation.clone(),
        star.qualifier.clone(),
        star.within_function.clone(),
        star.returning,
    )
}

/// Stars that only the narrowing rules remove, when `sql`, the pieces of one
/// builder joined in order, parses as a statement: each such star key maps to
/// how many stars with that key survive. Opaque holes are whitespace,
/// `sql_placeholder_N` markers may be dropped, and a clause left open at the
/// end may be closed with `TRUE`.
pub(in super::super) fn narrowed_stars(sql: &str) -> Option<FxHashMap<StarKey, usize>> {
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
    let counts = |narrow| {
        let mut stars = Vec::new();
        fragment_ast::collect_statements_with(&statements, false, narrow, &mut stars);
        let mut counts: FxHashMap<StarKey, usize> = FxHashMap::default();
        for star in &stars {
            *counts.entry(star_key(star)).or_default() += 1;
        }
        counts
    };
    let kept = counts(true);
    Some(
        counts(false)
            .into_iter()
            .filter_map(|(key, all)| {
                let surviving = kept.get(&key).copied().unwrap_or(0);
                (all > surviving).then_some((key, surviving))
            })
            .collect(),
    )
}

/// Whether `sql` holds a `sql_placeholder_N` marker: raw SQL text the extractor
/// could not recover. A bound value publishes as `$N`, not as a marker.
pub(in super::super) fn has_raw_hole(sql: &str) -> bool {
    const MARKER: &str = "sql_placeholder_";
    sql.match_indices(MARKER).any(|(at, _)| {
        sql.as_bytes()
            .get(at + MARKER.len())
            .is_some_and(u8::is_ascii_digit)
    })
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
mod tests;
