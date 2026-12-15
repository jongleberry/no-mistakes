use super::super::super::catalog::UnresolvedAdd;
use super::Catalogs;
use no_mistakes_postgres_engine::{SqlWriteColumns, SqlWriteFact};
use no_mistakes_postgres_sql::idents::relation_suffix_key;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;

impl Catalogs {
    pub(in super::super) fn missing_baseline_for(&self, write: &SqlWriteFact) -> bool {
        self.unresolved_adds
            .iter()
            .any(|add| add.missing_baseline && self.write_targets_unresolved_add(write, add))
    }

    pub(in super::super) fn has_unresolved_add_for(&self, write: &SqlWriteFact) -> bool {
        self.unresolved_adds
            .iter()
            .any(|add| self.write_targets_unresolved_add(write, add))
    }

    fn write_targets_unresolved_add(&self, write: &SqlWriteFact, add: &UnresolvedAdd) -> bool {
        let bare = relation_suffix_key(&write.table);
        add.bare == bare
            && self.write_schema_matches_add(write, add, bare)
            && write_may_assign_column(write, &add.column)
    }

    fn write_schema_matches_add(
        &self,
        write: &SqlWriteFact,
        add: &UnresolvedAdd,
        bare: &str,
    ) -> bool {
        if bare != write.table {
            return !write.table.starts_with("pg_temp.")
                && schema_matches_add(add, &write.table[..write.table.len() - bare.len() - 1]);
        }
        let Some(path) = self.write_search_path(bare) else {
            // A qualified DROP or replacement may have retired the provisional
            // replay without settling the ADD on other surviving schemas.
            let covered = add.replayed_bare
                && self
                    .combined
                    .get_exact(bare)
                    .is_some_and(|table| table.generated.contains(&add.column));
            return !covered && !self.known_tables.contains_key(&format!("pg_temp.{bare}"));
        };
        match self.scoped_target(bare, path) {
            Some(key) if key.starts_with("pg_temp.") => false,
            Some(key) if relation_suffix_key(&key) != key => {
                let winner = &key[..key.len() - bare.len() - 1];
                // An excluded earlier table may shadow the first known match.
                if let SqlCreationNamespace::Ordered(schemas) = path {
                    if add.missing_baseline
                        && schemas
                            .iter()
                            .take_while(|schema| schema.as_str() != winner)
                            .any(|schema| schema_matches_add(add, schema))
                    {
                        return true;
                    }
                }
                schema_matches_add(add, winner)
            }
            Some(_) => true,
            None => ordered_path_matches_add(add, path),
        }
    }
}

fn schema_matches_add(add: &UnresolvedAdd, schema: &str) -> bool {
    !add.retired_schemas.contains(schema)
        && add
            .schemas
            .as_ref()
            .is_none_or(|schemas| schemas.iter().any(|candidate| candidate == schema))
}

fn ordered_path_matches_add(add: &UnresolvedAdd, path: &SqlCreationNamespace) -> bool {
    let SqlCreationNamespace::Ordered(write_schemas) = path else {
        return true;
    };
    write_schemas
        .iter()
        .any(|schema| schema_matches_add(add, schema))
}

fn write_may_assign_column(write: &SqlWriteFact, target: &str) -> bool {
    match &write.columns {
        SqlWriteColumns::Named(columns) => columns.iter().enumerate().any(|(index, column)| {
            let key = write.column_keys.as_ref().and_then(|keys| keys.get(index));
            key.map_or_else(|| column.eq_ignore_ascii_case(target), |key| key == target)
        }),
        SqlWriteColumns::All => true,
        SqlWriteColumns::Positional(Some(0)) => false,
        SqlWriteColumns::Positional(None) if write.default_values => false,
        SqlWriteColumns::Positional(_) => true,
    }
}
