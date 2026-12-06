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
use messages::sql_finding;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
use ownership::column_findings;
use ownership::{column_findings_active, owner};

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
    let live = catalog::live_columns(&schema);
    let tracked = catalog::tracked_columns(&live, opts);
    let columns = catalog::column_index(&live).with_external_relations(&tracked);
    let mut findings = crate::codebase::rules::PostgresFindings::default();
    findings.extend(catalog::stale_extras(&live, &opts.extras, anchor));
    let mut dedup = crate::codebase::rules::VariantFindingDedup::for_root(root, sources);
    let schema_by_path: crate::fx::FxHashMap<_, _> = schema
        .iter()
        .map(|&file| {
            (
                file.path.as_path(),
                (file, catalog::temporary_timeline(file, opts)),
            )
        })
        .collect();
    let has_temporary_tracked = schema_by_path
        .values()
        .flat_map(|(_, timeline)| timeline)
        .any(|snapshot| !snapshot.tracked.is_empty());
    if tracked.is_empty() && !has_temporary_tracked {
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
        let schema_file = schema_by_path.get(file.path.as_path());
        let timeline = schema_file.map_or(&[][..], |(_, timeline)| timeline.as_slice());
        let search_path = |use_: &crate::codebase::postgres::statements::SqlColumnUseFact| {
            schema_file.and_then(|(schema, _)| {
                schema.search_path_before((use_.line, use_.position_column))
            })
        };
        for (select_index, select) in file.selects.iter().enumerate() {
            for (column_index, use_) in select.column_uses.iter().enumerate() {
                let active = catalog::active_catalog(timeline, use_);
                for finding in column_findings_active(
                    &rel,
                    std::slice::from_ref(use_),
                    opts,
                    &tracked,
                    &columns,
                    active,
                    search_path(use_),
                ) {
                    dedup.push(
                        &mut findings,
                        file,
                        SqlFactSite::Column(select_index, column_index),
                        source.as_deref(),
                        finding,
                    );
                }
            }
        }
        for (index, use_) in file.mutation_column_uses.iter().enumerate() {
            let active = catalog::active_catalog(timeline, use_);
            for finding in column_findings_active(
                &rel,
                std::slice::from_ref(use_),
                opts,
                &tracked,
                &columns,
                active,
                search_path(use_),
            ) {
                dedup.push(
                    &mut findings,
                    file,
                    SqlFactSite::MutationColumn(index),
                    source.as_deref(),
                    finding,
                );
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
