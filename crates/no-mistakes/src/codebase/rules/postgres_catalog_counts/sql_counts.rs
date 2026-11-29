use super::options::{Kind, Shape};
use crate::codebase::postgres::{SqlSchemaFileFacts, SqlUnanalyzableStatement};
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_postgres_sql::SqlQueryComplexity;
use std::collections::BTreeSet;
use std::path::Path;

pub(super) fn objects(
    root: &Path,
    files: &[&SqlSchemaFileFacts],
    shape: &Shape,
) -> Option<BTreeSet<String>> {
    let names = match shape.kind {
        Kind::SqlShape { shape: kind } => occurrences(root, files, |file| query_lines(file, kind)),
        Kind::SqlUnanalyzable => occurrences(root, files, |file| {
            file.unanalyzable_statements
                .iter()
                .enumerate()
                .map(|(index, SqlUnanalyzableStatement { line, .. })| (index, *line))
                .collect()
        }),
        _ => return None,
    };
    Some(
        names
            .into_iter()
            .filter(|name| !shape.exclude.iter().any(|pattern| pattern.is_match(name)))
            .collect(),
    )
}

fn occurrences(
    root: &Path,
    files: &[&SqlSchemaFileFacts],
    lines: impl Fn(&SqlSchemaFileFacts) -> Vec<(usize, usize)>,
) -> Vec<String> {
    files
        .iter()
        .flat_map(|file| {
            let path = relative_slash_path(root, &file.path);
            lines(file)
                .into_iter()
                .map(move |(index, line)| format!("{path}:{line}#{}", index + 1))
        })
        .collect()
}

fn query_lines(file: &SqlSchemaFileFacts, kind: SqlQueryComplexity) -> Vec<(usize, usize)> {
    file.complex_queries
        .iter()
        .enumerate()
        .filter_map(|(index, query)| query.kinds.contains(&kind).then_some((index, query.line)))
        .collect()
}
