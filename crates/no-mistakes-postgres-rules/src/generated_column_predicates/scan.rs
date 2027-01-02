use super::{CompiledOptions, RULE_ID};
use no_mistakes_postgres_engine::{
    rule_options::unrecoverable_sql, statements::SqlFactSite, EmbeddedSqlFileFacts,
    SqlBranchJudgment, SqlObligationVerdict, SqlSchemaFileFacts, SqlStatementFileFacts,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::{collections::BTreeMap, path::Path};
mod catalog;
pub use catalog::applied_moves;
mod messages;
mod ownership;
mod verdicts;
use catalog::{ColumnIndex, Tracked};
use messages::{sql_finding, unresolved_search_path_advisory};
use ownership::{column_checks_active, owner};
pub struct Evaluation<'a> {
    opts: &'a CompiledOptions,
    tracked: Vec<Tracked>,
    applied: BTreeMap<&'a Path, std::collections::BTreeSet<(usize, usize)>>,
    columns: ColumnIndex,
    schema_by_path: rustc_hash::FxHashMap<&'a Path, &'a SqlSchemaFileFacts>,
    temp_prefixes: BTreeMap<&'a Path, BTreeMap<String, catalog::LiveEntry>>,
}
impl<'a> Evaluation<'a> {
    pub fn prepare(
        schema: &[&'a SqlSchemaFileFacts],
        opts: &'a CompiledOptions,
        snapshots: &[&no_mistakes_postgres_engine::SchemaCatalog],
        emit: impl Fn(usize, String, String, String) -> RuleFinding,
    ) -> (Option<Self>, Vec<RuleFinding>) {
        let mut applied = BTreeMap::new();
        let tables = catalog::snapshot_tables(snapshots, opts.require_primary_key);
        let (live, temp_prefixes) = catalog::replay_schema(schema, &mut applied, tables);
        let tracked = catalog::tracked_columns(&live, opts);
        let columns = catalog::column_index(&live).with_external_relations(&tracked);
        let stale = catalog::stale_extras(&live, &opts.extras, emit);
        let schema_by_path: rustc_hash::FxHashMap<_, _> = schema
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
            return (None, stale);
        }

        (
            Some(Self {
                opts,
                tracked,
                columns,
                applied,
                schema_by_path,
                temp_prefixes,
            }),
            stale,
        )
    }
    pub fn has_permanent_columns(&self) -> bool {
        !self.tracked.is_empty()
    }
    pub fn checks(&self) -> Vec<String> {
        let opts = self.opts;
        [
            (opts.where_clause, "where"),
            (opts.join_clause, "join"),
            (opts.order_clause, "order-by"),
        ]
        .into_iter()
        .filter(|(enabled, _)| *enabled)
        .map(|(_, name)| name.to_string())
        .collect::<Vec<_>>()
    }
    pub fn judge(&self, check: &str, statement: &SqlStatementFileFacts) -> SqlBranchJudgment {
        verdicts::judge(check, statement, &self.tracked, &self.columns)
    }
    pub fn check_calls(
        &self,
        rel: &str,
        file: &EmbeddedSqlFileFacts,
        mut emit: impl FnMut(usize, RuleFinding),
    ) {
        let opts = self.opts;
        for (index, call) in file.calls.iter().enumerate() {
            if self.has_permanent_columns() && opts.fail_unanalyzable && call.is_unanalyzable() {
                emit(index,sql_finding(
                    rel,
                    call.line.max(1) as usize,
                    &unrecoverable_sql("executed SQL is not statically recoverable for generated column predicates"),
                    "unanalyzable",
                ));
            }
        }
    }

    pub fn evaluate(
        &self,
        rel: &str,
        file: &SqlStatementFileFacts,
        source: &str,
        mut emit: impl FnMut(SqlFactSite, RuleFinding),
        mut advise: impl FnMut(SqlObligationVerdict),
    ) {
        let opts = self.opts;
        let schema_file = self.schema_by_path.get(file.path.as_path()).copied();
        // Historical columns activate native migrations only.
        if schema_file.is_none() && !self.has_permanent_columns() {
            return;
        }
        if opts.fail_unanalyzable && file.parse_failed {
            for (site, line) in
                catalog::unhandled_failures(file, self.applied.get(file.path.as_path()))
            {
                emit(
                    site,
                    sql_finding(
                        rel,
                        line,
                        "SQL could not be analyzed for generated column predicates",
                        "unanalyzable",
                    ),
                );
            }
        }
        let mut temp_cursor = schema_file.and_then(|schema| {
            let prefix = self.temp_prefixes.get(schema.path.as_path())?;
            Some(
                catalog::TemporaryCursor::with_permanent(prefix.clone(), schema, opts)
                    .at_position(),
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
        let mut local = None;
        for (site, use_) in uses {
            let active = if let Some(cursor) = temp_cursor.as_mut() {
                cursor.advance_before((use_.line, use_.position_column));
                local = cursor.permanent_catalog().cloned();
                cursor.active_catalog()
            } else {
                None
            };
            let search_path = schema_file
                .and_then(|schema| schema.search_path_before((use_.line, use_.position_column)));
            let (tracked, columns) = local
                .as_deref()
                .map_or((&self.tracked, &self.columns), |(t, c)| (t, c));
            let checked = column_checks_active(
                rel,
                std::slice::from_ref(use_),
                opts,
                tracked,
                columns,
                active,
                search_path,
            );
            for finding in checked.findings {
                emit(site.clone(), finding);
            }
            for (line, clause, table, column) in checked.unresolved {
                advise(unresolved_search_path_advisory(
                    &opts.embedded,
                    rel,
                    source,
                    line,
                    clause,
                    &table,
                    &column,
                ));
            }
        }
    }
}
