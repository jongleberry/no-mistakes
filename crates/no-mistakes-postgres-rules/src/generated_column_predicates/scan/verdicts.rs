use super::{owner, ColumnIndex, Tracked};
use no_mistakes_postgres_engine::{
    SqlBranchJudgment, SqlColumnClause, SqlResidualReason, SqlStatementFileFacts,
};
#[cfg(test)]
mod tests;

pub(super) fn judge(
    check: &str,
    statement: &SqlStatementFileFacts,
    tracked: &[Tracked],
    columns: &ColumnIndex,
) -> SqlBranchJudgment {
    let clause = match check {
        "where" => SqlColumnClause::Where,
        "join" => SqlColumnClause::Join,
        _ => SqlColumnClause::OrderBy,
    };
    let mut unknown_owner = false;
    for use_ in statement
        .selects
        .iter()
        .flat_map(|select| select.column_uses.iter())
        .chain(&statement.mutation_column_uses)
        .filter(|use_| use_.clause == clause)
    {
        if !tracked.iter().any(|item| item.column == use_.column) {
            continue;
        }
        let Some(table) = owner(use_, columns) else {
            unknown_owner = true;
            continue;
        };
        if !columns.columns.contains_key(&table) {
            unknown_owner = true;
            continue;
        }
        if tracked
            .iter()
            .any(|item| item.matches_table(&table) && item.column == use_.column)
        {
            return SqlBranchJudgment::violation(true);
        }
    }
    if unknown_owner {
        SqlBranchJudgment::abstain(SqlResidualReason::UnresolvedColumnOwner)
    } else {
        SqlBranchJudgment::clear()
    }
}
