use super::{candidate, Catalogs};
use no_mistakes_postgres_engine::SqlWriteFact;
use no_mistakes_postgres_sql::dml::{GeneratedTable, GeneratedTableColumns};
use no_mistakes_postgres_sql::idents::{is_temporary_schema, relation_suffix_key};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use std::borrow::Cow;

impl Catalogs {
    pub(super) fn pending_on_path(&self, name: &str, path: &SqlCreationNamespace) -> bool {
        self.candidates(name, path, true).iter().any(|key| {
            !self.known_tables.contains_key(key)
                && !self.occupied_views.contains(key)
                && self.pending_sources.contains(key)
        })
    }

    // Stop at the first definite survivor. A possibly dropped table can
    // shadow later entries only in executions where it survived.
    fn reachable(&self, name: &str, path: &SqlCreationNamespace) -> Vec<String> {
        self.candidates(name, path, false)
    }

    fn candidates(&self, name: &str, path: &SqlCreationNamespace, pending: bool) -> Vec<String> {
        let present = |key: &str| {
            self.known_tables.contains_key(key)
                || self.occupied_views.contains(key)
                || (pending && self.pending_sources.contains(key))
        };
        let first = SqlCreationNamespace::mutation_key(Some(path), name, None, present);
        // An ordered CREATE can be the only candidate, with no qualified
        // entry for mutation_key to find.
        let SqlCreationNamespace::Ordered(schemas) = path else {
            return first.into_iter().map(Cow::into_owned).collect();
        };
        if let Some(temp) = first.filter(|key| {
            key.starts_with("pg_temp.") && !schemas.iter().any(|schema| schema == "pg_temp")
        }) {
            return vec![temp.into_owned()];
        }
        let mut keys = Vec::new();
        let mut placements = self.ordered_creations.get(name);
        for schema in schemas {
            let key = format!("{schema}.{name}");
            if present(&key) {
                if !keys.contains(&key) {
                    keys.push(key.clone());
                }
                if !self.possibly_dropped.contains(&key) {
                    break;
                }
            } else if placements.is_some_and(|path| path.contains(schema)) {
                keys.push(name.to_owned());
                placements = None;
            }
        }
        keys
    }

    pub(in super::super) fn scoped_target(
        &self,
        name: &str,
        path: &SqlCreationNamespace,
    ) -> Option<String> {
        let mut keys = self.reachable(name, path);
        (keys.len() == 1).then(|| keys.remove(0))
    }

    pub(in super::super) fn metadata<'a>(
        &self,
        catalog: &'a GeneratedTableColumns,
        name: &str,
    ) -> Option<Cow<'a, GeneratedTable>> {
        let Some(path) = self.write_search_path(name) else {
            return catalog.get(name).map(Cow::Borrowed);
        };
        let keys = self.reachable(name, path);
        let (first, rest) = keys.split_first()?;
        let table = catalog.get_exact(first)?;
        if rest.is_empty() {
            return Some(Cow::Borrowed(table));
        }
        let mut shared = table.clone();
        shared.name = name.to_owned();
        for key in rest {
            let other = catalog.get_exact(key)?;
            shared
                .generated
                .retain(|column| other.generated.contains(column));
            if shared.column_order != other.column_order {
                shared.column_order = None;
            }
        }
        (!shared.generated.is_empty()).then_some(Cow::Owned(shared))
    }

    pub(in super::super) fn uncertain_write_target(
        &self,
        catalog: &GeneratedTableColumns,
        write: &SqlWriteFact,
    ) -> bool {
        if let no_mistakes_postgres_engine::SqlWriteColumns::Positional(Some(width)) = write.columns
        {
            if !self.uncertain_positions.is_empty()
                && self
                    .relation_key(&write.table)
                    .and_then(|key| self.uncertain_positions.get(&key))
                    .is_some_and(|slots| {
                        slots
                            .iter()
                            .any(|&i| i < width && write.positional_defaults.get(i) != Some(&true))
                    })
            {
                return true;
            }
        }
        if !self.guarded_drops.is_empty()
            && self
                .relation_key(&write.table)
                .is_some_and(|key| self.guarded_drops.contains(&key))
        {
            return self.metadata(catalog, &write.table).is_some_and(|table| {
                // Unknown order already produces a positional diagnostic.
                if matches!(
                    write.columns,
                    no_mistakes_postgres_engine::SqlWriteColumns::Positional(_)
                ) && table.column_order.is_none()
                {
                    return false;
                }
                candidate::may_write(write, &table)
            });
        }
        let Some(path) = self.write_search_path(&write.table) else {
            return false;
        };
        let keys = self.reachable(&write.table, path);
        match keys.as_slice() {
            [] => catalog.any_candidate(&write.table, |table| candidate::may_write(write, table)),
            [key] if !self.known_tables.contains_key(key) && !self.occupied_views.contains(key) => {
                catalog
                    .get_exact(&write.table)
                    .is_some_and(|table| candidate::may_write(write, table))
            }
            [_] => false,
            _ => {
                let common = self.metadata(catalog, &write.table);
                keys.iter()
                    .filter_map(|key| catalog.get_exact(key))
                    .any(|table| {
                        candidate::may_write(write, table)
                            && !common
                                .as_ref()
                                .is_some_and(|shared| candidate::may_write(write, shared))
                    })
            }
        }
    }

    pub(in super::super) fn unqualified_ddl_candidate(
        &self,
        catalog: &GeneratedTableColumns,
        write: &SqlWriteFact,
    ) -> bool {
        let bare = relation_suffix_key(&write.table);
        if bare == write.table {
            return false;
        }
        let schema = &write.table[..write.table.len() - bare.len() - 1];
        if is_temporary_schema(schema)
            || self.known_tables.contains_key(&write.table)
            || self.occupied_views.contains(&write.table)
            || !self.ambient_tables.contains(bare)
        {
            return false;
        }
        catalog
            .get_exact(bare)
            .is_some_and(|table| candidate::may_write(write, table))
    }
}
