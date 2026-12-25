use super::options::{Kind, Shape};
use no_mistakes_postgres_engine::{SqlSchemaFileFacts, SqlStatementFileFacts};
use no_mistakes_postgres_sql::{
    parse::fingerprint_text, statement_facts::SqlFactSite, SqlQueryComplexity,
};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

type GroupedRows = BTreeMap<(PathBuf, usize, usize), BTreeSet<String>>;

pub(super) struct Key<'a> {
    pub(super) file: &'a str,
    pub(super) line: usize,
    pub(super) position: &'a str,
    pub(super) hash: Option<&'a str>,
}

pub(super) fn parse_key(object: &str) -> Option<Key<'_>> {
    let (path_line, tail) = object.rsplit_once('#')?;
    let (file, line_str) = path_line.rsplit_once(':')?;
    let line = line_str.parse().ok()?;
    let (ord, hash) = match tail.split_once('@') {
        Some((ord, hash)) if !hash.is_empty() && hash.bytes().all(|b| b.is_ascii_hexdigit()) => {
            (ord, Some(hash))
        }
        Some(_) => return None,
        None => (tail, None),
    };
    if ord.is_empty() || !ord.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let position = &object[..path_line.len() + 1 + ord.len()];
    Some(Key {
        file,
        line,
        position,
        hash,
    })
}

pub(super) fn objects(
    root: &Path,
    files: &[&SqlSchemaFileFacts],
    embedded_files: &[&SqlStatementFileFacts],
    shape: &Shape,
) -> Option<BTreeSet<String>> {
    let mut rows = GroupedRows::new();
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
                    file.unanalyzable_sql_lines
                        .iter()
                        .map(|(line, hash)| (*line, hash.as_str())),
                );
            }
        }
        _ => return None,
    }
    Some(
        occurrences(root, rows)
            .into_iter()
            .filter(|name| {
                let pos = parse_key(name).map_or(name.as_str(), |k| k.position);
                !shape
                    .exclude
                    .iter()
                    .any(|pattern| pattern.is_match(name) || pattern.is_match(pos))
            })
            .collect(),
    )
}

fn next_ordinal(ordinals: &mut BTreeMap<PathBuf, usize>, path: &Path) -> usize {
    let ordinal = ordinals.entry(path.to_path_buf()).or_insert(0);
    *ordinal += 1;
    *ordinal
}

fn query_rows(
    rows: &mut GroupedRows,
    ordinals: &mut BTreeMap<PathBuf, usize>,
    path: &Path,
    queries: &[no_mistakes_postgres_sql::SqlComplexQuery],
    kind: SqlQueryComplexity,
) {
    for query in queries {
        let ordinal = next_ordinal(ordinals, path);
        if query.kinds.contains(&kind) {
            rows.entry((path.to_path_buf(), query.line, ordinal))
                .or_default()
                .insert(query.statement_hash.clone());
        }
    }
}

fn embedded_query_rows(
    rows: &mut GroupedRows,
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
                rows.entry((path.clone(), plan.query.line, ordinal))
                    .or_default()
                    .insert(plan.query.statement_hash.clone());
            }
        }
    }
}

fn failure_rows<'a>(
    rows: &mut GroupedRows,
    ordinals: &mut BTreeMap<PathBuf, usize>,
    path: &Path,
    lines: impl Iterator<Item = (usize, &'a str)>,
) {
    for (line, hash) in lines {
        let ordinal = next_ordinal(ordinals, path);
        rows.entry((path.to_path_buf(), line, ordinal))
            .or_default()
            .insert(hash.to_owned());
    }
}

fn occurrences(root: &Path, rows: GroupedRows) -> Vec<String> {
    rows.into_iter()
        .map(|((path, line, ordinal), hashes)| {
            let path = relative_slash_path(root, &path);
            let hash = if hashes.len() == 1 {
                hashes.into_iter().next().unwrap_or_default()
            } else {
                fingerprint_text::short_hash(hashes)
            };
            format!("{path}:{line}#{ordinal}@{hash}")
        })
        .collect()
}

pub(super) fn location(object: &str) -> Option<(String, usize)> {
    parse_key(object).map(|key| (key.file.to_owned(), key.line))
}
