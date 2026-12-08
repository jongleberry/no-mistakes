use super::{CompiledOptions, RULE_ID};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::statements::{SqlColumnClause, SqlFactSite};
use crate::codebase::rules::config_diagnostic::ConfigAnchor;
use crate::codebase::ts_source::relative_slash_path;
use std::path::{Path, PathBuf};
mod catalog;
mod messages;
mod ownership;
mod verdicts;
use catalog::{ColumnIndex, Tracked};
use messages::{sql_finding, unresolved_search_path_advisory};
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
use ownership::column_findings;
use ownership::{column_checks_active, owner};

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    query_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    context: &dyn SqlFactContext,
    anchor: &ConfigAnchor,
) -> anyhow::Result<crate::codebase::rules::PostgresFindings> {
    let prepared = context.prepared();
    let sql_paths = crate::codebase::postgres::postgres_sql_paths(root, files, &opts.schema)?;
    let schema = sql_paths
        .iter()
        .map(|path| prepared.postgres_schema_file(path))
        .collect::<anyhow::Result<Vec<_>>>()?;
    let mut statements = Vec::new();
    let mut embedded = Vec::new();
    for path in &sql_paths {
        statements.extend(prepared.postgres_statements(path, None)?.iter());
    }
    for path in files
        .iter()
        .filter(|path| crate::codebase::dependencies::extract::is_indexable(path))
    {
        embedded.push(prepared.embedded_sql(path, &opts.embedded)?);
        statements.extend(
            prepared
                .postgres_statements(path, Some(&opts.embedded))?
                .iter(),
        );
    }
    let queries = crate::codebase::check_facts::PathMembership::new(query_files);
    let (live, temp_prefixes) = catalog::live_columns_and_temp_prefixes(&schema);
    let tracked = catalog::tracked_columns(&live, opts);
    let columns = catalog::column_index(&live).with_external_relations(&tracked);
    let mut findings = crate::codebase::rules::PostgresFindings::default();
    findings.extend(catalog::stale_extras(&live, &opts.extras, anchor));
    let mut dedup = crate::codebase::rules::VariantFindingDedup::for_root(root, sources);
    let schema_by_path: crate::fx::FxHashMap<_, _> = schema
        .iter()
        .map(|&file| (file.path.as_path(), file))
        .collect();
    if tracked.is_empty()
        && !schema.iter().any(|file| {
            catalog::has_tracked_temporary_tables(
                temp_prefixes.get(file.path.as_path()),
                file,
                opts,
            )
        })
    {
        return Ok(findings);
    }
    if !tracked.is_empty() && context.wants_sql_verdicts() {
        verdicts::record(root, opts, &embedded, &queries, &tracked, &columns, context)?;
    }
    for file in embedded.iter().filter(|file| queries.contains(&file.path)) {
        let rel = relative_slash_path(root, &file.path);
        for call in &file.calls {
            if opts.fail_unanalyzable && call.is_unanalyzable() {
                findings.push(sql_finding(
                    &rel,
                    call.line.max(1) as usize,
                    "executed SQL is not statically recoverable for generated column predicates",
                    "unanalyzable",
                ));
            }
        }
    }
    for file in statements
        .iter()
        .filter(|file| queries.contains(&file.path))
    {
        let rel = relative_slash_path(root, &file.path);
        let source =
            no_mistakes_rule_kernel::source_access::read_language_source(sources, &file.path);
        if opts.fail_unanalyzable && file.parse_failed {
            for (site, line) in file.parse_failure_sites() {
                dedup.push(
                    &mut findings,
                    file,
                    site,
                    source.as_deref(),
                    sql_finding(
                        &rel,
                        line,
                        "SQL could not be analyzed for generated column predicates",
                        "unanalyzable",
                    ),
                );
            }
        }
        let schema_file = schema_by_path.get(file.path.as_path()).copied();
        let mut temp_cursor = schema_file
            .filter(|file_facts| catalog::has_temporary_tables(file_facts))
            .map(|file_facts| {
                catalog::TemporaryCursor::with_permanent(
                    temp_prefixes
                        .get(file_facts.path.as_path())
                        .cloned()
                        .unwrap_or_default(),
                    file_facts,
                    opts,
                )
            });
        let mut uses: Vec<_> = file
            .selects
            .iter()
            .enumerate()
            .flat_map(|(select_index, select)| {
                select
                    .column_uses
                    .iter()
                    .enumerate()
                    .map(move |(column_index, use_)| {
                        (SqlFactSite::Column(select_index, column_index), use_)
                    })
            })
            .chain(
                file.mutation_column_uses
                    .iter()
                    .enumerate()
                    .map(|(index, use_)| (SqlFactSite::MutationColumn(index), use_)),
            )
            .collect();
        if temp_cursor.is_some() {
            uses.sort_by_key(|(_, use_)| (use_.line, use_.position_column));
        }
        for (site, use_) in uses {
            let active = if let Some(cursor) = temp_cursor.as_mut() {
                cursor.advance_before((use_.line, use_.position_column));
                cursor.active_catalog()
            } else {
                None
            };
            let search_path = schema_file
                .and_then(|schema| schema.search_path_before((use_.line, use_.position_column)));
            let checked = column_checks_active(
                &rel,
                std::slice::from_ref(use_),
                opts,
                &tracked,
                &columns,
                active,
                search_path,
            );
            for finding in checked.findings {
                dedup.push(&mut findings, file, site.clone(), source.as_deref(), finding);
            }
            for (line, clause, table, column) in checked.unresolved {
                context.record_sql_advisory(unresolved_search_path_advisory(
                    &opts.embedded,
                    &rel,
                    source.as_deref().unwrap_or(""),
                    line,
                    clause,
                    &table,
                    &column,
                ));
            }
        }
    }
    findings.sort();
    Ok(findings)
}

fn clause_enabled(clause: SqlColumnClause, opts: &CompiledOptions) -> bool {
    match clause {
        SqlColumnClause::Where => opts.where_clause,
        SqlColumnClause::Join => opts.join_clause,
        SqlColumnClause::OrderBy => opts.order_clause,
    }
}
