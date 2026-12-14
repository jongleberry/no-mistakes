use super::super::super::catalog::UnresolvedAdd;
use super::Catalogs;
use crate::codebase::postgres::idents::relation_suffix_key;
use crate::codebase::postgres::{SqlWriteColumns, SqlWriteFact};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;

impl Catalogs {
    pub(in super::super) fn scoped_target(
        &self,
        name: &str,
        path: &SqlCreationNamespace,
    ) -> Option<String> {
        let lookup = |skip: Option<&str>| {
            SqlCreationNamespace::mutation_key(Some(path), name, None, |key| {
                Some(key) != skip
                    && (self.known_tables.contains_key(key) || self.occupied_views.contains(key))
            })
        };
        let first = lookup(None)?;
        // A qualified write requires its target to survive. With an ordered
        // path a different relation may become visible after the drop.
        if matches!(path, SqlCreationNamespace::Ordered(_))
            && self.possibly_dropped.contains(first.as_ref())
            && lookup(Some(&first)).is_some()
        {
            return None;
        }
        Some(first.into_owned())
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
            return !self.known_tables.contains_key(&format!("pg_temp.{bare}"));
        };
        match self.scoped_target(bare, path) {
            Some(key) if key.starts_with("pg_temp.") => false,
            Some(key) if relation_suffix_key(&key) != key => {
                schema_matches_add(add, &key[..key.len() - bare.len() - 1])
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
