use no_mistakes_postgres_engine::{SqlWriteColumns, SqlWriteFact};
use no_mistakes_postgres_sql::dml::GeneratedTable;

pub(super) fn may_write(write: &SqlWriteFact, candidate: &GeneratedTable) -> bool {
    match &write.columns {
        SqlWriteColumns::Named(columns) => columns.iter().enumerate().any(|(index, column)| {
            let key = write.column_keys.as_ref().and_then(|keys| keys.get(index));
            key.map_or_else(
                || candidate.generated.contains(&column.to_ascii_lowercase()),
                |key| candidate.generated.contains(key),
            )
        }),
        SqlWriteColumns::Positional(Some(width)) if *width > 0 => {
            candidate.column_order.as_ref().map_or_else(
                || !candidate.generated.is_empty(),
                |order| {
                    order
                        .iter()
                        .take(*width)
                        .any(|column| candidate.generated.contains(column))
                },
            )
        }
        SqlWriteColumns::Positional(None) if !write.default_values => {
            !candidate.generated.is_empty()
        }
        SqlWriteColumns::Positional(_) => false,
        SqlWriteColumns::All => !candidate.generated.is_empty(),
    }
}
