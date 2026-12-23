use super::catalog_schema::{resolve_target, TargetSchema};
use super::{arbiter, convergence, generated, stable_columns, trigger, Catalog};
use crate::{SqlBranchJudgment, SqlVerdictStatus};
use no_mistakes_postgres_sql::statement_facts::{
    SqlFactSite, SqlInsertFact, SqlOnConflictAction, SqlStatementFileFacts,
};
use std::path::Path;

pub(super) fn collect_unparsed_findings(
    file: &SqlStatementFileFacts,
    out: &mut Vec<(SqlFactSite, usize, String)>,
) -> bool {
    let mut stop = false;
    if file.parse_failed && !file.parse_failures.is_empty() {
        collect_parse_failure_findings(&file.parse_failures, SqlFactSite::ParseFailure, out);
    } else if file.parse_failed && file.insert_keyword_count > file.inserts.len() {
        if file.insert_keyword_count > 1 {
            out.push((
                SqlFactSite::Origin,
                file.origin_line.max(1),
                "unparseable fragment carries more than one INSERT; hoist each statement".into(),
            ));
        } else if !file.has_top_level_not_exists {
            out.push((
                SqlFactSite::Origin,
                file.origin_line.max(1),
                "INSERT could not be proven replay-safe".into(),
            ));
        }
        stop = true;
    }
    collect_parse_failure_findings(
        &file.dynamic_execute_parse_failures,
        SqlFactSite::DynamicExecuteParseFailure,
        out,
    );
    stop
}

fn collect_parse_failure_findings(
    failures: &[crate::types::SqlUnanalyzableStatement],
    mk_site: fn(usize) -> SqlFactSite,
    out: &mut Vec<(SqlFactSite, usize, String)>,
) {
    out.extend(
        failures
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
                (mk_site(index), f.line.max(1), msg.into())
            }),
    );
}

/// Judge an enabled replay-safety obligation independently of finding priority.
pub fn judge_subcheck(
    check: &str,
    file: &SqlStatementFileFacts,
    catalog: &Catalog<'_>,
) -> SqlBranchJudgment {
    let mut unresolved = None;
    for insert in file
        .inserts
        .iter()
        .chain(&file.dynamic_execute_inserts)
        .filter(|insert| insert.executed)
    {
        let judgment = judge_insert(check, insert, &file.path, catalog);
        if judgment.status == SqlVerdictStatus::Violation {
            return judgment;
        }
        if judgment.status == SqlVerdictStatus::Abstain {
            unresolved = unresolved.or(judgment.reason);
        }
    }
    if let Some(reason) = unresolved {
        SqlBranchJudgment::abstain(reason)
    } else {
        SqlBranchJudgment::clear()
    }
}

fn judge_insert(
    check: &str,
    insert: &SqlInsertFact,
    insert_path: &Path,
    catalog: &Catalog<'_>,
) -> SqlBranchJudgment {
    if check == "replay-guard" {
        return if insert.guarded_select || insert.on_conflict.is_some() {
            SqlBranchJudgment::clear()
        } else {
            SqlBranchJudgment::violation(false)
        };
    }
    if check == "trigger-replay" && insert.guarded_select {
        if !known_table(insert, insert_path, catalog, true) {
            return SqlBranchJudgment::abstain("unknown-schema-table");
        }
        return outcome(trigger::judge_guarded_select(insert, insert_path, catalog));
    }
    if insert.guarded_select {
        return SqlBranchJudgment::clear();
    }
    let Some(conflict) = &insert.on_conflict else {
        return SqlBranchJudgment::clear();
    };
    if check == "trigger-replay" && conflict.action == SqlOnConflictAction::DoNothing {
        if !known_table(insert, insert_path, catalog, true) {
            return SqlBranchJudgment::abstain("unknown-schema-table");
        }
        return outcome(trigger::judge(insert, conflict, insert_path, catalog));
    }
    if conflict.action != SqlOnConflictAction::DoUpdate {
        return SqlBranchJudgment::clear();
    }
    let result = match check {
        "arbiter" => arbiter::judge(insert, conflict),
        "convergence" => convergence::judge(
            conflict,
            &stable_columns::of(insert, conflict, insert_path, catalog),
            true,
            false,
        ),
        "volatility" => convergence::judge(
            conflict,
            &stable_columns::of(insert, conflict, insert_path, catalog),
            false,
            true,
        ),
        "generated-arbiter" => {
            if !known_table(insert, insert_path, catalog, false) {
                return SqlBranchJudgment::abstain("unknown-schema-table");
            }
            match catalog.schema_catalog {
                Some(sc) => super::generated_catalog::judge(
                    insert,
                    conflict,
                    insert_path,
                    catalog.schema,
                    sc,
                    catalog.replays,
                ),
                None => generated::judge(
                    insert,
                    conflict,
                    insert_path,
                    catalog.schema,
                    catalog.replays,
                ),
            }
        }
        "trigger-replay" => {
            if !known_table(insert, insert_path, catalog, true) {
                return SqlBranchJudgment::abstain("unknown-schema-table");
            }
            trigger::judge(insert, conflict, insert_path, catalog)
        }
        _ => return SqlBranchJudgment::abstain("unknown-enabled-subcheck"),
    };
    outcome(result)
}

fn known_table(
    insert: &SqlInsertFact,
    insert_path: &Path,
    catalog: &Catalog<'_>,
    require_partition_chain: bool,
) -> bool {
    let Some(schema_catalog) = catalog.schema_catalog else {
        return catalog
            .schema
            .iter()
            .flat_map(|file| &file.tables)
            .any(|table| table.table_name.eq_ignore_ascii_case(&insert.table));
    };
    match resolve_target(insert, insert_path, catalog.schema, schema_catalog) {
        TargetSchema::Resolved {
            missing_partition_ancestor,
            ..
        } => !require_partition_chain || missing_partition_ancestor.is_none(),
        TargetSchema::MissingTable(_) => false,
    }
}

fn outcome(result: Option<String>) -> SqlBranchJudgment {
    match result {
        Some(message)
            if message.contains("cannot prove") || message.contains("missing from schema") =>
        {
            SqlBranchJudgment::abstain("unresolved-replay-safety")
        }
        Some(_) => SqlBranchJudgment::violation(false),
        None => SqlBranchJudgment::clear(),
    }
}
