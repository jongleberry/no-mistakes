use super::history::Catalogs;
use no_mistakes_postgres_engine::{
    SqlBranchJudgment, SqlResidualReason, SqlStatementFileFacts, SqlWriteColumns,
};
use no_mistakes_postgres_sql::dml::writes::positional_hits;

pub fn judge<'a>(
    check: &str,
    statement: &SqlStatementFileFacts,
    lookup: &dyn Fn(usize, usize) -> &'a Catalogs,
) -> SqlBranchJudgment {
    let mut unknown = false;
    for write in &statement.writes {
        let snapshot = lookup(write.line, write.column);
        let catalog = if check == "generated-write" {
            &snapshot.catalog
        } else {
            &snapshot.trigger
        };
        let Some(meta) = snapshot.metadata(catalog, &write.table) else {
            unknown |= !snapshot.known_complete(&write.table);
            continue;
        };
        let (violation, supplies_values) = match &write.columns {
            SqlWriteColumns::Named(columns) => (
                columns.iter().enumerate().any(|(index, column)| {
                    let key = write.column_keys.as_ref().and_then(|keys| keys.get(index));
                    key.map_or_else(
                        || meta.generated.contains(&column.to_ascii_lowercase()),
                        |key| meta.generated.contains(key),
                    )
                }),
                true,
            ),
            SqlWriteColumns::Positional(width) => {
                let supplies = width.is_some_and(|count| count > 0);
                let violation = if width.is_none() || meta.column_order.is_none() {
                    unknown = true;
                    false
                } else {
                    !positional_hits(
                        &meta,
                        *width,
                        if check == "generated-write" {
                            &write.positional_defaults
                        } else {
                            &[]
                        },
                        None,
                    )
                    .is_empty()
                };
                (violation, supplies)
            }
            SqlWriteColumns::All => (!meta.generated.is_empty(), true),
        };
        if violation {
            return SqlBranchJudgment::violation(true);
        }
        if supplies_values {
            unknown |= !snapshot.known_complete(&write.table);
        }
    }
    if unknown {
        SqlBranchJudgment::abstain(SqlResidualReason::UnknownRelationOrWriteWidth)
    } else {
        SqlBranchJudgment::clear()
    }
}

#[cfg(test)]
mod tests;
