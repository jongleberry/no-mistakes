use super::fingerprint;
use crate::codebase::check_facts::CheckFactMap;
use std::{collections::BTreeSet, path::Path};

pub(crate) fn line_digest(
    path: &Path,
    facts: &CheckFactMap,
    line: usize,
    span: Option<super::super::Span>,
    offset: Option<usize>,
) -> Option<String> {
    let postgres = facts.postgres();
    let mut parts = BTreeSet::new();
    if let Some(native) = postgres.ratchet_native_files.get(path) {
        let position: Option<sqlparser::tokenizer::Location> = offset.and_then(|offset| {
            let fact = postgres
                .statements
                .get(path)?
                .as_ref()
                .ok()?
                .iter()
                .flat_map(|statement| &statement.offset_uses)
                .nth(offset)?;
            (fact.line == line).then(|| (fact.line as u64, fact.column as u64).into())
        });
        parts.extend(
            native
                .statements
                .iter()
                .filter(|(range, _)| {
                    position.map_or_else(
                        || range.start.line <= line as u64 && (line as u64) <= range.end.line,
                        |point| range.start <= point && point < range.end,
                    )
                })
                .map(|(_, digest)| digest.clone()),
        );
    }
    if let Some(span) = span {
        if let Some(file) = facts.ts.get(path) {
            parts.extend(
                file.postgres()
                    .ratchet_calls
                    .calls
                    .iter()
                    .filter(|(call, _)| overlaps(**call, span))
                    .map(|(_, digest)| digest.clone()),
            );
        }
        for key in postgres
            .ratchet_non_ts
            .iter()
            .filter(|(file, _)| file == path)
        {
            let file = &postgres.non_ts_embedded[key];
            parts.extend(
                file.calls
                    .iter()
                    .filter(|call| overlaps(call.execution_range, span))
                    .filter_map(|call| call.sql_text.as_deref())
                    .map(fingerprint::sql_fingerprint),
            );
        }
    }
    (!parts.is_empty()).then(|| crate::check_ratchet::fingerprint(parts))
}

pub(super) fn overlaps(left: super::super::Span, right: super::super::Span) -> bool {
    left.0 < right.1 && left.1 > right.0
}

#[cfg(test)]
mod tests {
    use super::line_digest;
    use crate::codebase::check_facts::CheckFactMap;
    use crate::codebase::postgres::ratchet::native;
    use no_mistakes_postgres_sql::parse::fingerprint_text::lex_native_with_prefix;
    use std::path::PathBuf;

    #[test]
    fn line_digest_handles_missing_error_and_out_of_bounds_statement_offsets() {
        let path = PathBuf::from("/repo/db/query.sql");
        let sql = "SELECT * FROM orders;\n";
        let tokens = lex_native_with_prefix(sql);
        let mut prepared = crate::codebase::postgres::prepared::PreparedPostgresFacts::default();
        prepared
            .ratchet_native_files
            .insert(path.clone(), native::prepare(sql, &tokens, false));

        let make_facts = |prepared| CheckFactMap {
            postgres_payload: crate::codebase::postgres::check_analysis::map::PostgresMapFacts {
                prepared,
                ..Default::default()
            }
            .into_payload(),
            ..Default::default()
        };

        let missing_statements = make_facts(prepared.clone());
        assert!(line_digest(&path, &missing_statements, 1, None, Some(0)).is_some());

        let mut errored_statements = prepared.clone();
        errored_statements
            .statements
            .insert(path.clone(), Err(String::from("parse failed")));
        assert!(line_digest(&path, &make_facts(errored_statements), 1, None, Some(0)).is_some());

        let mut empty_statements = prepared;
        empty_statements
            .statements
            .insert(path.clone(), Ok(Default::default()));
        assert!(line_digest(&path, &make_facts(empty_statements), 1, None, Some(9)).is_some());
    }
}
