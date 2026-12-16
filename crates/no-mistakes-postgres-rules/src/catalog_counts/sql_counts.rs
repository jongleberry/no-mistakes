use super::options::{Kind, Shape};
use no_mistakes_postgres_engine::{SqlSchemaFileFacts, SqlStatementFileFacts};
use no_mistakes_postgres_sql::{statement_facts::SqlFactSite, SqlQueryComplexity};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn objects(
    root: &Path,
    files: &[&SqlSchemaFileFacts],
    embedded_files: &[&SqlStatementFileFacts],
    shape: &Shape,
) -> Option<BTreeSet<String>> {
    let mut rows = Vec::new();
    let mut ordinals = BTreeMap::<PathBuf, usize>::new();
    match shape.kind {
        Kind::SqlShape { shape: kind } => {
            for file in files {
                query_rows(
                    &mut rows,
                    &mut ordinals,
                    &file.path,
                    &file.complex_queries,
                    kind,
                );
            }
            embedded_query_rows(&mut rows, &mut ordinals, embedded_files, kind);
        }
        Kind::SqlUnanalyzable => {
            for file in files {
                failure_rows(
                    &mut rows,
                    &mut ordinals,
                    &file.path,
                    file.unanalyzable_sql_lines.iter().copied(),
                );
            }
        }
        _ => return None,
    }
    Some(
        occurrences(root, rows)
            .into_iter()
            .filter(|name| !shape.exclude.iter().any(|pattern| pattern.is_match(name)))
            .collect(),
    )
}

fn next_ordinal(ordinals: &mut BTreeMap<PathBuf, usize>, path: &Path) -> usize {
    let ordinal = ordinals.entry(path.to_path_buf()).or_insert(0);
    *ordinal += 1;
    *ordinal
}

fn query_rows(
    rows: &mut Vec<(PathBuf, usize, usize)>,
    ordinals: &mut BTreeMap<PathBuf, usize>,
    path: &Path,
    queries: &[no_mistakes_postgres_sql::SqlComplexQuery],
    kind: SqlQueryComplexity,
) {
    for query in queries {
        let ordinal = next_ordinal(ordinals, path);
        if query.kinds.contains(&kind) {
            rows.push((path.to_path_buf(), query.line, ordinal));
        }
    }
}

fn embedded_query_rows(
    rows: &mut Vec<(PathBuf, usize, usize)>,
    ordinals: &mut BTreeMap<PathBuf, usize>,
    files: &[&SqlStatementFileFacts],
    kind: SqlQueryComplexity,
) {
    // Alternatives share a physical start even when earlier substitutions
    // change the SQL column. Keep the executor separate from the displayed path.
    let mut starts = BTreeMap::new();
    for file in files {
        // A batch can append the same declaration twice. Match its nth use
        // across alternatives without collapsing repetitions within a batch.
        let mut uses = BTreeMap::<_, usize>::new();
        for (index, plan) in file.plan_queries.iter().enumerate() {
            let locations = file.variant_locations.as_ref();
            let position =
                locations.and_then(|sites| sites.position(SqlFactSite::PlanQuery(index)));
            let path = position
                .and_then(|p| p.source_path.as_ref())
                .unwrap_or(&file.path);
            let start = locations.zip(position).and_then(|(sites, p)| {
                let offset = p.source_offset?;
                let expansion = sites
                    .grouping_invocations
                    .get(&SqlFactSite::PlanQuery(index));
                let occurrence = uses.entry((path, offset, expansion)).or_default();
                *occurrence += 1;
                Some((
                    &file.path,
                    sites.call_index,
                    path,
                    offset,
                    expansion,
                    *occurrence,
                ))
            });
            let ordinal = match start {
                Some(key) => *starts
                    .entry(key)
                    .or_insert_with(|| next_ordinal(ordinals, path)),
                None => next_ordinal(ordinals, path),
            };
            // Reusing the ordinal lets the result set union matches across variants.
            if plan.query.kinds.contains(&kind) {
                rows.push((path.clone(), plan.query.line, ordinal));
            }
        }
    }
}

fn failure_rows(
    rows: &mut Vec<(PathBuf, usize, usize)>,
    ordinals: &mut BTreeMap<PathBuf, usize>,
    path: &Path,
    lines: impl Iterator<Item = usize>,
) {
    for line in lines {
        let ordinal = next_ordinal(ordinals, path);
        rows.push((path.to_path_buf(), line, ordinal));
    }
}

fn occurrences(root: &Path, rows: Vec<(PathBuf, usize, usize)>) -> Vec<String> {
    rows.into_iter()
        .map(|(path, line, ordinal)| {
            let path = relative_slash_path(root, &path);
            format!("{path}:{line}#{ordinal}")
        })
        .collect()
}

pub(super) fn location(object: &str) -> Option<(String, usize)> {
    let (path_line, _) = object.rsplit_once('#')?;
    let (path, line) = path_line.rsplit_once(':')?;
    Some((path.into(), line.parse().ok()?))
}
