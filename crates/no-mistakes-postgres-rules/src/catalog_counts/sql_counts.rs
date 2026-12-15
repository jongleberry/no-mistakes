use super::options::{Kind, Shape};
use no_mistakes_postgres_engine::SqlSchemaFileFacts;
use no_mistakes_postgres_sql::SqlQueryComplexity;
use no_mistakes_rule_kernel::paths::relative_slash_path;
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
            file.unanalyzable_sql_lines
                .iter()
                .copied()
                .enumerate()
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

pub(super) fn location(object: &str) -> Option<(String, usize)> {
    let (path_line, _) = object.rsplit_once('#')?;
    let (path, line) = path_line.rsplit_once(':')?;
    Some((path.into(), line.parse().ok()?))
}
