use super::{is_uuid, ColumnUuid, Columns};
use no_mistakes_postgres_engine::SqlResidualReason;

#[derive(Clone, Copy)]
pub(super) struct ColumnOwner<'a> {
    // Keep the SQL spelling for identity checks before catalog fallback.
    pub(super) source_table: &'a str,
    pub(super) table: &'a str,
    pub(super) column: ColumnUuid,
    pub(super) runtime: bool,
}

impl Columns<'_> {
    pub(super) fn resolve_owner<'a>(
        &'a self,
        table: &'a str,
        column: &str,
        candidates: Option<&'a [String]>,
    ) -> Result<ColumnOwner<'a>, SqlResidualReason> {
        const UNRESOLVED: SqlResidualReason = SqlResidualReason::UnresolvedColumnOwner;
        if !table.is_empty() {
            return self.find_column(table, column)?.ok_or(UNRESOLVED);
        }
        let mut owner = None;
        for candidate in candidates.ok_or(UNRESOLVED)? {
            if let Some(found) = self.find_column(candidate, column)? {
                if owner.is_some() {
                    return Err(SqlResidualReason::AmbiguousColumnOwner);
                }
                owner = Some(found);
            }
        }
        owner.ok_or(UNRESOLVED)
    }

    fn find_column<'a>(
        &'a self,
        table: &'a str,
        column: &str,
    ) -> Result<Option<ColumnOwner<'a>>, SqlResidualReason> {
        if let Some(name) = self.name(table) {
            return Ok(self
                .column_type(table, name, column)?
                .map(|column| ColumnOwner {
                    source_table: table,
                    table: name,
                    column,
                    runtime: false,
                }));
        }
        let columns = self
            .catalog
            .runtime_table_columns(table)
            .ok_or(SqlResidualReason::UnresolvedColumnOwner)?;
        let Some(column) = columns.iter().find(|entry| entry.name == column) else {
            return Ok(None);
        };
        if column.type_uncertainty.is_some() || column.data_type.is_empty() {
            return Err(SqlResidualReason::UnresolvedColumnOwner);
        }
        Ok(Some(ColumnOwner {
            source_table: table,
            table,
            column: ColumnUuid {
                uuid: is_uuid(&column.data_type),
                probe_key: false,
            },
            runtime: true,
        }))
    }

    fn name(&self, table: &str) -> Option<&str> {
        self.catalog
            .bounded_relation(table)
            .map(|relation| relation.name.as_str())
            .or_else(|| {
                self.catalog
                    .view_relation(table)
                    .map(|view| view.name.as_str())
            })
            .or_else(|| {
                self.catalog
                    .builtin_relation(table)
                    .map(|relation| relation.name)
            })
    }
    fn column_type(
        &self,
        table: &str,
        name: &str,
        column: &str,
    ) -> Result<Option<ColumnUuid>, SqlResidualReason> {
        if let Some(col) = self
            .tables
            .get(name)
            .and_then(|columns| columns.get(column))
        {
            return Ok(Some(*col));
        }
        if let Some(builtin) = self.catalog.builtin_relation(table) {
            return builtin
                .column_presence(column)
                .map(|present| present.then_some(ColumnUuid::direct(false)))
                .ok_or(SqlResidualReason::UnresolvedColumnOwner);
        }
        if self.catalog.view_relation(table).is_some()
            && self
                .catalog
                .view_column_names(table)
                .is_none_or(|columns| columns.contains(column))
        {
            return Err(SqlResidualReason::UnresolvedColumnOwner);
        }
        Ok(None)
    }
}
