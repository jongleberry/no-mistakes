//! ON CONFLICT replay-safety judgments over statement facts.

mod arbiter;
mod catalog_inline;
mod catalog_schema;
mod catalog_triggers;
pub use catalog_triggers::catalog_triggers;
mod convergence;
mod generated;
mod generated_catalog;
mod installed;
pub use installed::InstalledTriggers;
mod trigger;
mod trigger_writes;
mod verdicts;
mod where_noop;
pub use verdicts::judge_subcheck;

#[cfg(test)]
mod coverage_more_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod coverage_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod expression_arbiter_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod installed_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod trigger_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod where_noop_gap_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod where_noop_tests;

use crate::catalog::SchemaCatalog;
use crate::types::SqlSchemaFileFacts;
use no_mistakes_postgres_sql::statement_facts::{
    SqlFactSite, SqlInsertFact, SqlOnConflictAction, SqlStatementFileFacts, SqlTriggerFact,
    SqlValueForm,
};

#[derive(Copy, Clone)]
pub struct Catalog<'a> {
    pub schema: &'a [SqlSchemaFileFacts],
    pub schema_catalog: Option<&'a SchemaCatalog>,
    pub triggers: &'a [SqlTriggerFact],
    pub replay_safe: &'a [String],
    pub check_convergence: bool,
    pub check_volatility: bool,
    pub check_arbiter: bool,
    pub check_triggers: bool,
    pub check_generated: bool,
    pub trigger_writes: &'a [(String, Vec<String>)],
}

pub fn judge_file(file: &SqlStatementFileFacts, catalog: &Catalog<'_>) -> Vec<(usize, String)> {
    judge_file_with_sites(file, catalog)
        .into_iter()
        .map(|(_, line, message)| (line, message))
        .collect()
}

pub fn judge_file_with_sites(
    file: &SqlStatementFileFacts,
    catalog: &Catalog<'_>,
) -> Vec<(SqlFactSite, usize, String)> {
    let installed = catalog
        .check_triggers
        .then(|| InstalledTriggers::with_schema_catalog(catalog.triggers, catalog.schema_catalog));
    judge_file_with_prepared_triggers(file, catalog, installed.as_ref())
}

pub fn judge_file_with_prepared_triggers(
    file: &SqlStatementFileFacts,
    catalog: &Catalog<'_>,
    installed: Option<&InstalledTriggers>,
) -> Vec<(SqlFactSite, usize, String)> {
    let mut findings = Vec::new();
    if file.parse_failed && !file.parse_failures.is_empty() {
        findings.extend(
            file.parse_failures
                .iter()
                .enumerate()
                .filter(|(_, f)| {
                    f.insert_keyword_count > f.recovered_insert_count
                        && (f.insert_keyword_count > 1 || !f.has_top_level_not_exists)
                })
                .map(|(index, f)| {
                    let msg = if f.insert_keyword_count > 1 {
                        "unparseable fragment carries more than one INSERT; hoist each statement"
                    } else {
                        "INSERT could not be proven replay-safe"
                    };
                    (SqlFactSite::ParseFailure(index), f.line.max(1), msg.into())
                }),
        );
    } else if file.parse_failed && file.insert_keyword_count > file.inserts.len() {
        if file.insert_keyword_count > 1 {
            findings.push((
                SqlFactSite::Origin,
                file.origin_line.max(1),
                "unparseable fragment carries more than one INSERT; hoist each statement".into(),
            ));
            return findings;
        }
        if !file.has_top_level_not_exists {
            findings.push((
                SqlFactSite::Origin,
                file.origin_line.max(1),
                "INSERT could not be proven replay-safe".into(),
            ));
        }
        return findings;
    }
    for (index, insert) in file.inserts.iter().enumerate() {
        if !insert.executed {
            continue;
        }
        if let Some(message) = judge_insert(insert, catalog, installed, &file.path) {
            findings.push((SqlFactSite::Insert(index), insert.line.max(1), message));
        }
    }
    findings
}

fn judge_insert(
    insert: &SqlInsertFact,
    catalog: &Catalog<'_>,
    installed: Option<&InstalledTriggers<'_>>,
    path: &std::path::Path,
) -> Option<String> {
    let triggers = || {
        installed.into_iter().flat_map(|p| {
            p.at_relation(
                path,
                (insert.line, insert.column),
                &insert.catalog_table,
                &insert.table,
            )
        })
    };
    if insert.guarded_select {
        return catalog
            .check_triggers
            .then(|| trigger::judge_guarded_select_with_triggers(insert, path, catalog, triggers()))
            .flatten();
    }
    let Some(conflict) = &insert.on_conflict else {
        return Some("INSERT must include ON CONFLICT or a conjunctive WHERE NOT EXISTS".into());
    };
    if conflict.action == SqlOnConflictAction::DoNothing {
        return catalog
            .check_triggers
            .then(|| trigger::judge_with_triggers(insert, conflict, path, catalog, triggers()))
            .flatten();
    }
    if catalog.check_arbiter {
        if let Some(msg) = arbiter::judge(insert, conflict) {
            return Some(msg);
        }
    }
    if catalog.check_convergence || catalog.check_volatility {
        if let Some(msg) = convergence::judge(
            conflict,
            catalog.check_convergence,
            catalog.check_volatility,
        ) {
            return Some(msg);
        }
    }
    if catalog.check_generated {
        let message = match catalog.schema_catalog {
            Some(sc) => generated_catalog::judge(insert, conflict, path, catalog.schema, sc),
            None => generated::judge(insert, conflict, catalog.schema),
        };
        if message.is_some() {
            return message;
        }
    }
    catalog
        .check_triggers
        .then(|| trigger::judge_with_triggers(insert, conflict, path, catalog, triggers()))
        .flatten()
}

pub fn form_is_excluded(form: &SqlValueForm, column: &str) -> bool {
    matches!(form, SqlValueForm::Excluded { column: name } if name.eq_ignore_ascii_case(column))
}

pub fn form_is_self(form: &SqlValueForm, column: &str) -> bool {
    matches!(form, SqlValueForm::SelfRef { column: name } if name.eq_ignore_ascii_case(column))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
